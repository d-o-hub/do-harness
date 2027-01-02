# Print an optspec for argparse to handle cmd's options that are independent of any subcommand.
function __fish_do_harness_global_optspecs
    string join \n root= config= q/quiet output= dry-run h/help V/version
end

function __fish_do_harness_needs_command
    # Figure out if the current invocation already has a command.
    set -l cmd (commandline -opc)
    set -e cmd[1]
    argparse -s (__fish_do_harness_global_optspecs) -- $cmd 2>/dev/null
    or return
    if set -q argv[1]
        # Also print the command, so this can be used to figure out what it is.
        echo $argv[1]
        return 1
    end
    return 0
end

function __fish_do_harness_using_subcommand
    set -l cmd (__fish_do_harness_needs_command)
    test -z "$cmd"
    and return 1
    contains -- $cmd[1] $argv
end

complete -c do-harness -n "__fish_do_harness_needs_command" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_needs_command" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_needs_command" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_needs_command" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_needs_command" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_needs_command" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_needs_command" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "version" -d 'Print CLI version information'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "verify" -d 'Run computational sensors'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "check" -d 'Run computational sensors'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "migrate" -d 'Migrate do-harness.toml to the current configuration schema'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "list" -d 'List sensor names'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "ls" -d 'List sensor names'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "revalidate" -d 'Report which scenarios, sensors, and checks an observed change invalidates, without running anything'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "explain" -d 'Explain which sensors the current change selects, without running them'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "lint" -d 'Lint the feedforward guides (AGENTS.md and skills) against the sensors'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "status" -d 'Report verification evidence freshness without running sensors'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "sync" -d 'Refresh `origin/main` and reconcile the local `main` branch'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "latest-main" -d 'Refresh `origin/main` and reconcile the local `main` branch'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "pr" -d 'Deterministic PR analysis (read-only; works in any git repository)'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "skills" -d 'Inspect and select skills by progressive disclosure'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "init-db" -d 'Apply pending database migrations'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "seed" -d 'Seed invariants from plans/invariants.json'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "init" -d 'Scaffold a harness workspace in a target directory'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "setup" -d 'Configure optional web pack dependencies and environment after `init`'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "task" -d 'Inspect and export task state'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "trace" -d 'Record and list interaction traces'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "distill" -d 'Extract a heuristic from a resolved trace into a skill. Review output against the anti-AI-slop checklist (.agents/skills/skill-creator/references/anti_ai_slop.md)'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "errors" -d 'Inspect and clear fail-fast error signatures'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "loc" -d 'Report line-of-code state for the 500-LOC invariant'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "split" -d 'Extract a large top-level item into a sibling module'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "helpers" -d 'Run the shipped helper sensors natively (commitlint/deps/audit/magic-numbers)'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "eval" -d 'Validate skill structure and benchmark skill evals'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "hook" -d 'Manage git hooks that run `do-harness verify`'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "doctor" -d 'Run diagnostic checks on binary resolution and git hook health'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "metrics" -d 'Report harness trends: sensor stats, strikes, eval pass-rate history'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "report" -d 'Export recorded sensor executions (durations, exit codes, failures)'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "timeline" -d 'Render an offline timeline of saved verification attempts (issue #647)'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "sensor" -d 'Scaffold and validate a new sensor entry'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "learn" -d 'Draft skill/guide updates from sensors that keep firing (never applies them)'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "overlap" -d 'Rank skill pairs by guidance overlap (Tier-2 distinctiveness advisory)'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "maintenance" -d 'Prune old beats and compact the state database'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "cleanup" -d 'Reclaim build output, checkout worktrees, or orphaned checkouts'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "release" -d 'Release tooling: derive the next version, compose, validate, and seed the `GitHub` Release body, and record or reconcile the publication journal'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "docs" -d 'Verify the CLI-generated documentation blocks; `--write` rewrites them'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "invariants" -d 'Guard the architecture decision record (`plans/invariants.json`)'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "compliance" -d 'Print compliance mapping to OWASP Agentic Top 10, NIST AI RMF, and EU AI Act'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "audit-chain" -d 'Recompute workflow event hash chain and report first divergence'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "dora" -d 'Derive DORA deployment metrics from git history (deterministic, read-only)'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "ci-explain" -d 'Explain a CI run\'s failures and cancellations with local repro commands'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "ci" -d 'Explain a CI run\'s failures and cancellations with local repro commands'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "completions" -d 'Generate shell completions'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "man" -d 'Generate man page documentation'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "feedback" -d 'Manage impact-gated feedback and issue proposals'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "job" -d 'Run and inspect explicitly invoked unattended jobs'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "design-review" -d 'Run an opt-in fresh-context design review (works in any git repository)'
complete -c do-harness -n "__fish_do_harness_needs_command" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand version" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand version" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand version" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand version" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand version" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand version" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand version" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand version" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'
junit\t'`JUnit` XML: one `<testcase>` per sensor for CI test tabs and annotations'"
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l set -d 'Run only the sensors in this development signal set' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l since -d 'Run only sensors applicable to the committed range `merge-base(<REF>, HEAD)..HEAD`; combine with `--changed` to union committed and uncommitted paths' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l only -d 'Run only the named sensor (repeatable or comma-separated)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l exclude -d 'Exclude named sensors from the run' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l jobs -d 'Maximum workspace concurrency with `--workspaces`; otherwise the maximum sensors in flight (overrides `jobs` in do-harness.toml)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l workspaces -d 'Select workspace directories or configs matching this root-relative glob' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l unchanged -d 'Reuse recorded passing beats for sensors whose declared inputs are unchanged: `warn` (default) executes and advises, `skip` reuses without executing (requires --record), `run` always executes' -r -f -a "warn\t'Execute the sensor, but print an advisory when a recorded pass is eligible for reuse (the conservative default: evidence stays fresh)'
skip\t'Reuse the eligible recorded pass without executing the sensor'
run\t'Execute unconditionally; no reuse lookup at all'"
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l task -d 'Scope records and fail-fast strikes to this task id (or \'global\')' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l evidence -d 'Write a machine-readable evidence artifact to path' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l approver -d 'Approver identity recorded with `--bless` (defaults to `DO_HARNESS_APPROVER` or the git user email)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l fail-fast -d 'Halt at the first failing sensor'
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l simulate -d 'Print the execution plan and exit without spawning a sensor or writing evidence (a pre-flight for agents and CI cost checks)'
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l changed -d 'Run only sensors applicable to the working-tree change'
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l record -d 'Persist beats and error signatures into the state database'
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l global -d 'Record unscoped beats in the global namespace'
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l strict -d 'Enforce strong evidence: exit non-zero on skips or missing timing/exit codes'
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l bless -d 'Lower or initialize blessed findings baselines from this run (requires --record; a bless never raises a baseline)'
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand verify" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'
junit\t'`JUnit` XML: one `<testcase>` per sensor for CI test tabs and annotations'"
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l set -d 'Run only the sensors in this development signal set' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l since -d 'Run only sensors applicable to the committed range `merge-base(<REF>, HEAD)..HEAD`; combine with `--changed` to union committed and uncommitted paths' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l only -d 'Run only the named sensor (repeatable or comma-separated)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l exclude -d 'Exclude named sensors from the run' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l jobs -d 'Maximum workspace concurrency with `--workspaces`; otherwise the maximum sensors in flight (overrides `jobs` in do-harness.toml)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l workspaces -d 'Select workspace directories or configs matching this root-relative glob' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l unchanged -d 'Reuse recorded passing beats for sensors whose declared inputs are unchanged: `warn` (default) executes and advises, `skip` reuses without executing (requires --record), `run` always executes' -r -f -a "warn\t'Execute the sensor, but print an advisory when a recorded pass is eligible for reuse (the conservative default: evidence stays fresh)'
skip\t'Reuse the eligible recorded pass without executing the sensor'
run\t'Execute unconditionally; no reuse lookup at all'"
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l task -d 'Scope records and fail-fast strikes to this task id (or \'global\')' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l evidence -d 'Write a machine-readable evidence artifact to path' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l approver -d 'Approver identity recorded with `--bless` (defaults to `DO_HARNESS_APPROVER` or the git user email)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l fail-fast -d 'Halt at the first failing sensor'
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l simulate -d 'Print the execution plan and exit without spawning a sensor or writing evidence (a pre-flight for agents and CI cost checks)'
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l changed -d 'Run only sensors applicable to the working-tree change'
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l record -d 'Persist beats and error signatures into the state database'
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l global -d 'Record unscoped beats in the global namespace'
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l strict -d 'Enforce strong evidence: exit non-zero on skips or missing timing/exit codes'
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l bless -d 'Lower or initialize blessed findings baselines from this run (requires --record; a bless never raises a baseline)'
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand check" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand migrate" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand migrate" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand migrate" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand migrate" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand migrate" -l diff -d 'Preview the required changes without writing (the default)'
complete -c do-harness -n "__fish_do_harness_using_subcommand migrate" -l write -d 'Apply the changes; refuses conflicts it cannot resolve'
complete -c do-harness -n "__fish_do_harness_using_subcommand migrate" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand migrate" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand migrate" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand migrate" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand list" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand list" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand list" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand list" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand list" -l sets -d 'List development signal-set names instead of sensors'
complete -c do-harness -n "__fish_do_harness_using_subcommand list" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand list" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand list" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand list" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand ls" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand ls" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand ls" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand ls" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand ls" -l sets -d 'List development signal-set names instead of sensors'
complete -c do-harness -n "__fish_do_harness_using_subcommand ls" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand ls" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand ls" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand ls" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand revalidate" -l set -d 'Report scope for this development signal set (default: all sensors)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand revalidate" -l input -d 'Typed revalidation input file (JSON, schema version 1): paths an external trigger observed as changed, and whether that inventory is provably complete' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand revalidate" -l since -d 'Observe the committed range `merge-base(<REF>, HEAD)..HEAD`' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand revalidate" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand revalidate" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand revalidate" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand revalidate" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand revalidate" -l changed -d 'Observe working-tree changes'
complete -c do-harness -n "__fish_do_harness_using_subcommand revalidate" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand revalidate" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand revalidate" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand revalidate" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand explain" -l set -d 'Explain this development signal set (default: all sensors)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand explain" -l since -d 'Select by the committed range `merge-base(<REF>, HEAD)..HEAD`' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand explain" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand explain" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand explain" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand explain" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand explain" -l changed -d 'Select by working-tree change instead of listing everything'
complete -c do-harness -n "__fish_do_harness_using_subcommand explain" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand explain" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand explain" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand explain" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand lint" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand lint" -l only -d 'Report only this check; repeatable. An unknown name is a usage error that lists the valid checks, so this help does not repeat them and cannot drift from the linter\'s own table' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand lint" -l max-warnings -d 'Fail when the warning count exceeds this budget' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand lint" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand lint" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand lint" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand lint" -l strict -d 'Fail on any warning (a zero warning budget)'
complete -c do-harness -n "__fish_do_harness_using_subcommand lint" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand lint" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand lint" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand lint" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand status" -l set -d 'Check evidence for this development signal set' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand status" -l evidence -d 'Read evidence from this file instead of the default artifact' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand status" -l since -d 'Require evidence for the committed range `merge-base(<REF>, HEAD)..HEAD`' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand status" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand status" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand status" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand status" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand status" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand status" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand status" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand status" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand sync" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand sync" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand sync" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand sync" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand sync" -l switch -d 'Check out `main` first when the current branch is clean'
complete -c do-harness -n "__fish_do_harness_using_subcommand sync" -l read-only -d 'Query the advertised `origin/main` without fetching or switching'
complete -c do-harness -n "__fish_do_harness_using_subcommand sync" -l reset-diverged -d 'Back up and hard-reset a diverged `main` onto `origin/main` (implies switching to `main`; refuses a dirty worktree)'
complete -c do-harness -n "__fish_do_harness_using_subcommand sync" -l status -d 'Include verification evidence freshness (no sensors run)'
complete -c do-harness -n "__fish_do_harness_using_subcommand sync" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand sync" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand sync" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand sync" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand latest-main" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand latest-main" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand latest-main" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand latest-main" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand latest-main" -l switch -d 'Check out `main` first when the current branch is clean'
complete -c do-harness -n "__fish_do_harness_using_subcommand latest-main" -l read-only -d 'Query the advertised `origin/main` without fetching or switching'
complete -c do-harness -n "__fish_do_harness_using_subcommand latest-main" -l reset-diverged -d 'Back up and hard-reset a diverged `main` onto `origin/main` (implies switching to `main`; refuses a dirty worktree)'
complete -c do-harness -n "__fish_do_harness_using_subcommand latest-main" -l status -d 'Include verification evidence freshness (no sensors run)'
complete -c do-harness -n "__fish_do_harness_using_subcommand latest-main" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand latest-main" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand latest-main" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand latest-main" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "no-effect" -d 'Report the prospective merge impact of a PR or revision range'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "review" -d 'Emit the semantic residual: changed units evidence could not prove'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "ready" -d 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "readiness" -d 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "check" -d 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "approve-runs" -d 'Approve the held workflow runs of a release pull request; anything outside the release policy (branch, workflow, actor) is listed and left for human review'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "checks" -d 'Classify a pull request\'s CI checks and commit statuses; fail closed on unknown'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "waivers" -d 'Classify patch-coverage residue: waivable classes and lines needing tests'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "disposition" -d 'Record a structured disposition for a review, thread, comment, or finding'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "findings" -d 'Collect and classify findings (annotations, code scanning, artifacts) and track issues'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "sweep" -d 'Orchestrate a deterministic, sequential PR sweep (read-only by default)'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "explain" -d 'Explain one operation\'s effective repository rule, read-only and without any `gh` call: `merge` currently resolves `author_policy` only'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "update-base" -d 'Update a pull request\'s branch to the latest base without overwriting author work (default is read-only; `--execute` acts only on an authorized own/known-bot head)'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and not __fish_seen_subcommand_from no-effect review ready readiness check approve-runs checks waivers disposition findings sweep explain update-base help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from no-effect" -l base -d 'Base revision (local mode; requires --head)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from no-effect" -l head -d 'Head revision (local mode; requires --base)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from no-effect" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from no-effect" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from no-effect" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from no-effect" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from no-effect" -l no-fetch -d 'Do not fetch the commits the proof needs'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from no-effect" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from no-effect" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from no-effect" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from no-effect" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from review" -l base -d 'Base revision (local mode; requires --head)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from review" -l head -d 'Head revision (local mode; requires --base)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from review" -l view -d 'Review payload view' -r -f -a "audit\t'Full audit report including exempt and proven changes'
agent\t'Compact agent-facing envelope with review-required content'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from review" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from review" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from review" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from review" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from review" -l recompute -d 'Ignore the cached report and recompute from scratch'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from review" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from review" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from review" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from review" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from ready" -l expected-receipt -d 'Re-validate a previously issued authorization receipt (the full `pr ready --format json` report file). The snapshot is recomputed' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from ready" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from ready" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from ready" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from ready" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from ready" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from ready" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from ready" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from ready" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from readiness" -l expected-receipt -d 'Re-validate a previously issued authorization receipt (the full `pr ready --format json` report file). The snapshot is recomputed' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from readiness" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from readiness" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from readiness" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from readiness" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from readiness" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from readiness" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from readiness" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from readiness" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from check" -l expected-receipt -d 'Re-validate a previously issued authorization receipt (the full `pr ready --format json` report file). The snapshot is recomputed' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from check" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from check" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from check" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from check" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from check" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from check" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from check" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from check" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from approve-runs" -l branch -d 'Release branch to approve (must match `release/*`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from approve-runs" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from approve-runs" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from approve-runs" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from approve-runs" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from approve-runs" -l dry-run -d 'List the runs that would be approved without approving anything'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from approve-runs" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from approve-runs" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from approve-runs" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from checks" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from checks" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from checks" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from checks" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from checks" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from checks" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from checks" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from checks" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -l base -d 'Base revision (local mode; requires --head)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -l head -d 'Head revision (local mode; requires --base)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -l patch -d 'Patch file (unified diff) instead of a revision range' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -l lcov -d 'Measured lcov report to classify' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -l since -d 'Previous lcov report: also report the changed lines covered since' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -l strip-prefix -d 'Prefix stripped from `SF:` paths (a CI checkout path)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -l format -d 'Output format; `text` prints the paste-ready review comment' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from waivers" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from disposition" -l decision -d 'Decision for the item (fixed, non-actionable, or waived)' -r -f -a "fixed\t''
non-actionable\t''
waived\t''"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from disposition" -l head -d 'Full head commit SHA to bind the disposition to' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from disposition" -l reason -d 'Concrete rationale for the decision' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from disposition" -l evidence -d 'Optional evidence SHA (required if decision is fixed)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from disposition" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from disposition" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from disposition" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from disposition" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from disposition" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from disposition" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from disposition" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from disposition" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from findings" -l issues -d 'Issue creation mode: `plan` (preview only) or `create`' -r -f -a "plan\t''
create\t''"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from findings" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from findings" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from findings" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from findings" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from findings" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from findings" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from findings" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from findings" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -l pr -d 'Sweep only this pull request number' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -l wait -d 'Wait bound (seconds) for CI and post-merge verification' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -l author-policy -d 'Who this sweep may merge: `owned` (default) or `owned-or-external-green`. Overrides `[pr] author_policy`' -r -f -a "owned\t'Only own/bot/admin-authored pull requests (the default)'
owned-or-external-green\t'Also an external author\'s pull request, but only when it is fully green'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -l all -d 'Sweep every open pull request'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -l dry-run -d 'Read-only inventory and report (the default)'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -l execute -d 'Authorize owned/bot branch updates and auto-merge disarm'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -l merge -d 'Also authorize eligible merges and closures (requires --execute)'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from sweep" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from explain" -l author-policy -d 'Who `pr sweep` may merge: `owned` (default) or `owned-or-external-green`. Overrides `[pr] author_policy`' -r -f -a "owned\t'Only own/bot/admin-authored pull requests (the default)'
owned-or-external-green\t'Also an external author\'s pull request, but only when it is fully green'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from explain" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from explain" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from explain" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from explain" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from explain" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from explain" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from explain" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from explain" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from update-base" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from update-base" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from update-base" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from update-base" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from update-base" -l execute -d 'Execute the update (default is a read-only report)'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from update-base" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from update-base" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from update-base" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from update-base" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from help" -f -a "no-effect" -d 'Report the prospective merge impact of a PR or revision range'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from help" -f -a "review" -d 'Emit the semantic residual: changed units evidence could not prove'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from help" -f -a "ready" -d 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from help" -f -a "approve-runs" -d 'Approve the held workflow runs of a release pull request; anything outside the release policy (branch, workflow, actor) is listed and left for human review'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from help" -f -a "checks" -d 'Classify a pull request\'s CI checks and commit statuses; fail closed on unknown'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from help" -f -a "waivers" -d 'Classify patch-coverage residue: waivable classes and lines needing tests'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from help" -f -a "disposition" -d 'Record a structured disposition for a review, thread, comment, or finding'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from help" -f -a "findings" -d 'Collect and classify findings (annotations, code scanning, artifacts) and track issues'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from help" -f -a "sweep" -d 'Orchestrate a deterministic, sequential PR sweep (read-only by default)'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from help" -f -a "explain" -d 'Explain one operation\'s effective repository rule, read-only and without any `gh` call: `merge` currently resolves `author_policy` only'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from help" -f -a "update-base" -d 'Update a pull request\'s branch to the latest base without overwriting author work (default is read-only; `--execute` acts only on an authorized own/known-bot head)'
complete -c do-harness -n "__fish_do_harness_using_subcommand pr; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and not __fish_seen_subcommand_from suggest drift docs refresh-validator help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and not __fish_seen_subcommand_from suggest drift docs refresh-validator help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and not __fish_seen_subcommand_from suggest drift docs refresh-validator help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and not __fish_seen_subcommand_from suggest drift docs refresh-validator help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and not __fish_seen_subcommand_from suggest drift docs refresh-validator help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and not __fish_seen_subcommand_from suggest drift docs refresh-validator help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and not __fish_seen_subcommand_from suggest drift docs refresh-validator help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and not __fish_seen_subcommand_from suggest drift docs refresh-validator help" -f -a "suggest" -d 'Rank skills by relevance to a query using metadata only'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and not __fish_seen_subcommand_from suggest drift docs refresh-validator help" -f -a "drift" -d 'Check manifest-managed shared skills against their pinned digests'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and not __fish_seen_subcommand_from suggest drift docs refresh-validator help" -f -a "docs" -d 'Check that `docs/skills.md` documents exactly the skills in the tree and that relative links in skill entry points resolve; `--fix` rebuilds the catalog table'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and not __fish_seen_subcommand_from suggest drift docs refresh-validator help" -f -a "refresh-validator" -d 'Replace only the installed skill-creator structure validator'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and not __fish_seen_subcommand_from suggest drift docs refresh-validator help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from suggest" -l query -d 'Task description to match against skill metadata' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from suggest" -l limit -d 'Maximum number of candidates to return' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from suggest" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from suggest" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from suggest" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from suggest" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from suggest" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from suggest" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from suggest" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from suggest" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from drift" -l manifest -d 'Manifest to read; defaults to `.agents/skills-manifest.toml`' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from drift" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from drift" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from drift" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from drift" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from drift" -l strict -d 'Fail (exit 2) when no manifest exists instead of passing with "nothing to check"'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from drift" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from drift" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from drift" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from drift" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from docs" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from docs" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from docs" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from docs" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from docs" -l fix -d 'Rebuild the catalog table from skill frontmatter, keeping stated purposes and leaving new rows empty for the author to fill'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from docs" -l commands -d 'Validate documented `do-harness` invocations against the compiled Clap tree. Covers skill files, their referenced examples, and reverse completeness for `docs/cli.md`'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from docs" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from docs" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from docs" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from docs" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from refresh-validator" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from refresh-validator" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from refresh-validator" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from refresh-validator" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from refresh-validator" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from refresh-validator" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from refresh-validator" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from help" -f -a "suggest" -d 'Rank skills by relevance to a query using metadata only'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from help" -f -a "drift" -d 'Check manifest-managed shared skills against their pinned digests'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from help" -f -a "docs" -d 'Check that `docs/skills.md` documents exactly the skills in the tree and that relative links in skill entry points resolve; `--fix` rebuilds the catalog table'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from help" -f -a "refresh-validator" -d 'Replace only the installed skill-creator structure validator'
complete -c do-harness -n "__fish_do_harness_using_subcommand skills; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand init-db" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand init-db" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand init-db" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand init-db" -l check -d 'Report pending migrations and exit non-zero when any are pending'
complete -c do-harness -n "__fish_do_harness_using_subcommand init-db" -l dry-run -d 'Report pending migrations without applying them (exit 0)'
complete -c do-harness -n "__fish_do_harness_using_subcommand init-db" -s y -l yes -d 'Skip the interactive confirmation prompt'
complete -c do-harness -n "__fish_do_harness_using_subcommand init-db" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand init-db" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand init-db" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand seed" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand seed" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand seed" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand seed" -l prune -d 'Delete invariants no longer present in plans/invariants.json'
complete -c do-harness -n "__fish_do_harness_using_subcommand seed" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand seed" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand seed" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand seed" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -l language -d 'Language pack to scaffold (default: detect from the repository)' -r -f -a "rust\t'Rust sensor pack (fmt/check/clippy/test/loc) plus check scripts'
generic\t'No built-in sensors; commented sensor stubs to fill in'
web\t'Web UI sensor pack: viewport text audit, axe accessibility, and console noise sensors (Playwright runners plus the shipped `scripts/web-ui/` audit library)'
node\t'Node/Web JS/TS language pack (typecheck, lint, test, build)'
python\t'Python language pack (ruff lint/format, optional typecheck, pytest)'
go\t'Go language pack (gofmt, go vet/test, optional staticcheck)'"
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -l force -d 'Overwrite existing files'
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -l no-seed -d 'Do not seed invariants'
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -l minimal -d 'Minimal setup without extra skills'
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -l no-gitignore -d 'Skip creating/modifying .gitignore'
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -l inspect -d 'Inspect repository and report candidate signals without writing files'
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand init" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and not __fish_seen_subcommand_from web help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and not __fish_seen_subcommand_from web help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and not __fish_seen_subcommand_from web help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and not __fish_seen_subcommand_from web help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and not __fish_seen_subcommand_from web help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and not __fish_seen_subcommand_from web help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and not __fish_seen_subcommand_from web help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and not __fish_seen_subcommand_from web help" -f -a "web" -d 'Bootstrap the web audit pack: check the playwright/@axe-core/playwright/ lighthouse peer dependencies, install what is missing, and patch `do-harness.toml` with the `WEB_AUDIT_*` environment block'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and not __fish_seen_subcommand_from web help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and __fish_seen_subcommand_from web" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and __fish_seen_subcommand_from web" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and __fish_seen_subcommand_from web" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and __fish_seen_subcommand_from web" -s y -l yes -d 'Skip the interactive install prompt and install missing dependencies'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and __fish_seen_subcommand_from web" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and __fish_seen_subcommand_from web" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and __fish_seen_subcommand_from web" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and __fish_seen_subcommand_from web" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and __fish_seen_subcommand_from help" -f -a "web" -d 'Bootstrap the web audit pack: check the playwright/@axe-core/playwright/ lighthouse peer dependencies, install what is missing, and patch `do-harness.toml` with the `WEB_AUDIT_*` environment block'
complete -c do-harness -n "__fish_do_harness_using_subcommand setup; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "ready" -d 'Print the deterministic readiness projection (read-only, #753)'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "claim" -d 'Atomically claim a task for one worker (cooperative, opt-in)'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "release" -d 'Release the caller\'s own claim with its fencing token'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "recover" -d 'Explicitly recover an abandoned claim; the old token becomes stale'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "claims" -d 'List claims, active first, in stable task order'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "dep" -d 'Manage dependency edges between tasks'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "barrier" -d 'Record an integration barrier receipt after combined predecessor work was verified in the integration checkout'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "export" -d 'Write the task list to plans/tasks.json or specified output'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "import" -d 'Validate plans/tasks.json against the state database'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "list" -d 'Print tasks from the state database'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "show" -d 'Show details for a specific task'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "context" -d 'Assemble a bounded, read-only resume context for a task'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "add" -d 'Add a task in `pending` state'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "advance" -d 'Advance the task\'s subtask pointer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "done" -d 'Mark a task done once its sensor-gated subtasks have passed'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "fail" -d 'Mark a task failed'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "remove" -d 'Remove or cancel a task'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and not __fish_seen_subcommand_from ready claim release recover claims dep barrier export import list show context add advance done fail remove help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from ready" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from ready" -l revision -d 'Integrated revision the barrier evidence must be bound to; defaults to the workspace HEAD' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from ready" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from ready" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from ready" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from ready" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from ready" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from ready" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from ready" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claim" -l owner -d 'Opaque worker identity (session id, host, or human-chosen name)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claim" -l scope -d 'Declared write scope (path glob). Conservative hint: claims with overlapping or undeclared scopes are refused while another claim is active' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claim" -l revision -d 'Integrated revision the barrier evidence must be bound to; defaults to the workspace HEAD' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claim" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claim" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claim" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claim" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claim" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claim" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claim" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from release" -l claim -d 'Opaque claim token printed by `task claim`' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from release" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from release" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from release" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from release" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from release" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from release" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from release" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from recover" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from recover" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from recover" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from recover" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from recover" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from recover" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from recover" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claims" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claims" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claims" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claims" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claims" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claims" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claims" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from claims" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from dep" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from dep" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from dep" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from dep" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from dep" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from dep" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from dep" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from dep" -f -a "add" -d 'Declare that a task must not start before another task is done'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from dep" -f -a "remove" -d 'Remove a dependency edge'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from dep" -f -a "list" -d 'List every dependency edge in stable order'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from dep" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from barrier" -l revision -d 'Exact integrated revision the verification ran against' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from barrier" -l predecessor -d 'Accepted predecessor revision, `<task-id>=<revision>`. Repeatable' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from barrier" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from barrier" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from barrier" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from barrier" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from barrier" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from barrier" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from barrier" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from export" -s o -l output -d 'Output file path or - for stdout' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from export" -l format -d 'Output format (json/text)' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from export" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from export" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from export" -l stdout -d 'Write directly to stdout instead of file'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from export" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from export" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from export" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from export" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from import" -l file -d 'Snapshot file (defaults to plans/tasks.json under the root)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from import" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from import" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from import" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from import" -l check -d 'Exit non-zero when the snapshot and database drift'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from import" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from import" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from import" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from import" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from list" -l status -d 'Filter tasks by status (pending, `in_progress`, completed, failed)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from list" -l method -d 'Filter tasks by method name' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from list" -l parent -d 'Filter tasks by parent ID' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from list" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from list" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from list" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from list" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from list" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from list" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from list" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from list" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from show" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from show" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from show" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from show" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from show" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from show" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from show" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from show" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -l max-bytes -d 'Maximum rendered bytes; task identity and the next action always survive, so a very small budget is a floor, not a truncation' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -l dispatch-check -d 'Opt-in obsolete-assignment detection (#744): compare the task\'s declared paths at a planning revision against a target revision. Format: `<planning-sha>:<target-sha>:<path1,path2,...>`. Read-only; only exact evidence still valid at the target justifies a skip' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -l prior-context -d 'Opt-in incremental skill context (#890): a prior context scope (repository, task, worktree, policy) the caller still holds. Unchanged skill references are omitted; changed or unknown ones are always included. Format: `<repo>:<task-id>:<worktree>:<policy>`' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -l advisory-file -d 'Opt-in advisory recommendation fixture (#890): a local JSON file with `scope` and `hint` fields. Advisory provenance is shown separately; suggestions are never executed' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -l peer-summary -d 'Opt-in peer findings summary (#890 optional): a local JSON file with redacted peer findings. Detail reads are caller-requested' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from context" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from add" -l method -d 'Name of HTN method defined in plans/methods.json' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from add" -l parent -d 'Parent task id' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from add" -l precondition -d 'Recorded precondition guard' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from add" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from add" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from add" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from add" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from add" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from add" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from add" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from advance" -l claim -d 'Claim token; required when the task is actively claimed' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from advance" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from advance" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from advance" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from advance" -l dry-run -d 'Perform dry run without state changes'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from advance" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from advance" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from advance" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from done" -l claim -d 'Claim token; required when the task is actively claimed' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from done" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from done" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from done" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from done" -l dry-run -d 'Perform dry run without state changes'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from done" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from done" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from done" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from fail" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from fail" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from fail" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from fail" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from fail" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from fail" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from fail" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from remove" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from remove" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from remove" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from remove" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from remove" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from remove" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from remove" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "ready" -d 'Print the deterministic readiness projection (read-only, #753)'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "claim" -d 'Atomically claim a task for one worker (cooperative, opt-in)'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "release" -d 'Release the caller\'s own claim with its fencing token'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "recover" -d 'Explicitly recover an abandoned claim; the old token becomes stale'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "claims" -d 'List claims, active first, in stable task order'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "dep" -d 'Manage dependency edges between tasks'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "barrier" -d 'Record an integration barrier receipt after combined predecessor work was verified in the integration checkout'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "export" -d 'Write the task list to plans/tasks.json or specified output'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "import" -d 'Validate plans/tasks.json against the state database'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "list" -d 'Print tasks from the state database'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "show" -d 'Show details for a specific task'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "context" -d 'Assemble a bounded, read-only resume context for a task'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "add" -d 'Add a task in `pending` state'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "advance" -d 'Advance the task\'s subtask pointer'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "done" -d 'Mark a task done once its sensor-gated subtasks have passed'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "fail" -d 'Mark a task failed'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "remove" -d 'Remove or cancel a task'
complete -c do-harness -n "__fish_do_harness_using_subcommand task; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and not __fish_seen_subcommand_from add list find sessions help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and not __fish_seen_subcommand_from add list find sessions help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and not __fish_seen_subcommand_from add list find sessions help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and not __fish_seen_subcommand_from add list find sessions help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and not __fish_seen_subcommand_from add list find sessions help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and not __fish_seen_subcommand_from add list find sessions help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and not __fish_seen_subcommand_from add list find sessions help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and not __fish_seen_subcommand_from add list find sessions help" -f -a "add" -d 'Record a trace of an executed command and its resolution'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and not __fish_seen_subcommand_from add list find sessions help" -f -a "list" -d 'Print traces for a session'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and not __fish_seen_subcommand_from add list find sessions help" -f -a "find" -d 'Find recorded traces by a literal fragment of a command, error, or resolution'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and not __fish_seen_subcommand_from add list find sessions help" -f -a "sessions" -d 'List distinct trace session identifiers'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and not __fish_seen_subcommand_from add list find sessions help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from add" -l session -d 'Session identifier grouping related traces' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from add" -l task -d 'Owning task id' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from add" -l command -d 'The command that was executed' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from add" -l error-diff -d 'Error diff or failure output captured' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from add" -l resolution-steps -d 'Steps taken to resolve the failure' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from add" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from add" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from add" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from add" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from add" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from add" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from add" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from list" -l session -d 'Session identifier' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from list" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from list" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from list" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from list" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from list" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from list" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from list" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from list" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from find" -l query -d 'Literal text to match; `%` and `_` are matched literally' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from find" -l limit -d 'Maximum number of matches' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from find" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from find" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from find" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from find" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from find" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from find" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from find" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from find" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from sessions" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from sessions" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from sessions" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from sessions" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from sessions" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from sessions" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from sessions" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from sessions" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from help" -f -a "add" -d 'Record a trace of an executed command and its resolution'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from help" -f -a "list" -d 'Print traces for a session'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from help" -f -a "find" -d 'Find recorded traces by a literal fragment of a command, error, or resolution'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from help" -f -a "sessions" -d 'List distinct trace session identifiers'
complete -c do-harness -n "__fish_do_harness_using_subcommand trace; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l skill -d 'Skill the heuristic belongs to' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l pattern -d 'Generalized pattern to record' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l description -d 'When the pattern applies' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l from-trace -d 'Source trace id; required as evidence of a resolved fix' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l min-strikes -d 'Strike count at or above which a signature sculpts a scaffold (default: the fail-fast threshold)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l task -d 'Scope strike lookup to this task id' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l from-strikes -d 'Generate a starter skill scaffold from recorded sensor strikes (AGENTS.md §6 steering loop) instead of distilling from a trace'
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l to-fixture -d 'Raise the skill\'s pass-rate bar after this recovery (review ticks anti-AI-slop checklist first)'
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -l dry-run -d 'Perform dry run without modifying skill files'
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand distill" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and not __fish_seen_subcommand_from list clear help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and not __fish_seen_subcommand_from list clear help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and not __fish_seen_subcommand_from list clear help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and not __fish_seen_subcommand_from list clear help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and not __fish_seen_subcommand_from list clear help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and not __fish_seen_subcommand_from list clear help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and not __fish_seen_subcommand_from list clear help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and not __fish_seen_subcommand_from list clear help" -f -a "list" -d 'List fail-fast error signatures (prefixed with `sensor:`)'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and not __fish_seen_subcommand_from list clear help" -f -a "clear" -d 'Clear fail-fast error signatures (`--sensor sensor:<name>`)'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and not __fish_seen_subcommand_from list clear help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from list" -l task -d 'Scope to one task id' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from list" -l scope -d 'Filter by workstream scope (`branch:<name>`, `task:<id>`, `global`, or `all` for every workstream)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from list" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from list" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from list" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from list" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from list" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from list" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from list" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from list" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from clear" -l sensor -d 'Only clear this signature key (e.g. `sensor:<name>`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from clear" -l task -d 'Only clear signatures for this task id' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from clear" -l scope -d 'Only clear signatures for this workstream scope (`branch:<name>`, `task:<id>`, `global`, or `all` for every workstream)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from clear" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from clear" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from clear" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from clear" -l force -d 'Allow clearing every workstream without a filter'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from clear" -l dry-run -d 'Perform dry run without clearing'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from clear" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from clear" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from clear" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from help" -f -a "list" -d 'List fail-fast error signatures (prefixed with `sensor:`)'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from help" -f -a "clear" -d 'Clear fail-fast error signatures (`--sensor sensor:<name>`)'
complete -c do-harness -n "__fish_do_harness_using_subcommand errors; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -l dir -d 'Scan directory, relative to workspace root (repeatable or comma-separated)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -l ext -d 'Scan extension (repeatable or comma-separated, e.g. rs, ts, tsx)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -l test-globs -d 'Glob for a file the ceiling does not gate (repeatable or comma-separated). Defaults to the conventional test paths (`tests/**`, `**/tests/**`, `**/*_test.*`, `**/*_tests.*`, `**/tests.*`); pass an empty value to gate every measured file' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -l warn -d 'Show only files at or above the 450-line decomposition threshold'
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -l strict -d 'Fail (exit 1) when any measured file exceeds the 500-line ceiling, or when the resolved scope matches no file at all. This is the gate the `loc` sensor runs; without it the command only reports'
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand loc" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand split" -l target -d 'Name the sibling module instead of deriving it from the item' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand split" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand split" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand split" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand split" -l dry-run -d 'Print the plan without writing files'
complete -c do-harness -n "__fish_do_harness_using_subcommand split" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand split" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand split" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -f -a "commitlint" -d 'Enforce conventional commits with lowercase subjects (commitlint sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -f -a "deps" -d 'Dependency-direction and cargo-deny gate (deps sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -f -a "ci-workflow-costs" -d 'Machine-readable CI workflow cost report and baseline validity check (ci-workflow-costs sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -f -a "audit" -d '`RustSec` advisory scan via cargo-audit (audit sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -f -a "privacy" -d 'Non-placeholder email addresses in the shipped templates, skills, or `AGENTS.md` (privacy sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -f -a "promotions" -d 'Coherence gate for recorded `*-promotion` decisions against the shipped guardian-proxy default features (check-promotions sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -f -a "untrusted-ingest" -d 'Prove the attacker-controlled ingest skills hold no dynamic-execution sink (untrusted-ingest sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -f -a "repo-links" -d 'No shipped surface may name this repository where the current one is meant (repo-links sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -f -a "magic-numbers" -d 'Numeric literals that carry meaning must be named constants (magic-numbers sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and not __fish_seen_subcommand_from commitlint deps ci-workflow-costs audit privacy promotions untrusted-ingest repo-links magic-numbers help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from commitlint" -l message -d 'Lint the single subject in FILE (git commit-msg hook)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from commitlint" -l count -d 'History window size (default 1; env: `DO_HARNESS_COMMITLINT_COUNT`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from commitlint" -l range -d 'Lint every subject in a git rev-list range' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from commitlint" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from commitlint" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from commitlint" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from commitlint" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from commitlint" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from commitlint" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from commitlint" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from deps" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from deps" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from deps" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from deps" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from deps" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from deps" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from deps" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from ci-workflow-costs" -l baseline -d 'Baseline metrics dataset (default: `plans/ci-workflow-costs.json` under the workspace root)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from ci-workflow-costs" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from ci-workflow-costs" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from ci-workflow-costs" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from ci-workflow-costs" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from ci-workflow-costs" -l check -d 'Validate the dataset and print the verdict instead of the report'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from ci-workflow-costs" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from ci-workflow-costs" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from ci-workflow-costs" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from ci-workflow-costs" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from audit" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from audit" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from audit" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from audit" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from audit" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from audit" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from audit" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from privacy" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from privacy" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from privacy" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from privacy" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from privacy" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from privacy" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from privacy" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from promotions" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from promotions" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from promotions" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from promotions" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from promotions" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from promotions" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from promotions" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from untrusted-ingest" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from untrusted-ingest" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from untrusted-ingest" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from untrusted-ingest" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from untrusted-ingest" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from untrusted-ingest" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from untrusted-ingest" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from repo-links" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from repo-links" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from repo-links" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from repo-links" -l self-test -d 'Prove both directions over a synthetic tree instead of scanning'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from repo-links" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from repo-links" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from repo-links" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from repo-links" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from magic-numbers" -l limit -d 'Findings printed before the count; `0` prints every finding' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from magic-numbers" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from magic-numbers" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from magic-numbers" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from magic-numbers" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from magic-numbers" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from magic-numbers" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from magic-numbers" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from help" -f -a "commitlint" -d 'Enforce conventional commits with lowercase subjects (commitlint sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from help" -f -a "deps" -d 'Dependency-direction and cargo-deny gate (deps sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from help" -f -a "ci-workflow-costs" -d 'Machine-readable CI workflow cost report and baseline validity check (ci-workflow-costs sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from help" -f -a "audit" -d '`RustSec` advisory scan via cargo-audit (audit sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from help" -f -a "privacy" -d 'Non-placeholder email addresses in the shipped templates, skills, or `AGENTS.md` (privacy sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from help" -f -a "promotions" -d 'Coherence gate for recorded `*-promotion` decisions against the shipped guardian-proxy default features (check-promotions sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from help" -f -a "untrusted-ingest" -d 'Prove the attacker-controlled ingest skills hold no dynamic-execution sink (untrusted-ingest sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from help" -f -a "repo-links" -d 'No shipped surface may name this repository where the current one is meant (repo-links sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from help" -f -a "magic-numbers" -d 'Numeric literals that carry meaning must be named constants (magic-numbers sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand helpers; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l skill -d 'Restrict evaluation to this skill directory name' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l approver -d 'Approver identity recorded with `--bless` (defaults to `DO_HARNESS_APPROVER` or the git user email)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l agent-cmd -d 'Run once per eval case instead of the deterministic walkthrough. cwd is the sandbox root; the prompt is in `$DO_HARNESS_PROMPT` and on stdin. Captured output is redacted and bounded; stdout is saved to `agent_stdout.txt` for assertions' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l agent-timeout -d 'Kill an agent run after this many seconds' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l agent-env -d 'Pass NAME from the caller\'s environment into agent trials (repeatable). Unnamed inherited variables are scrubbed and HOME starts fresh per trial' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l agent-executor -d 'Verify an external isolation mechanism (a container/VM wrapper) before any trial runs; a template with {cmd} (the agent command) and optional {root} (the sandbox path). A failed probe refuses the run instead of falling back to trusted-local' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l agent-network -d 'Declared network reach of isolated trials: `blocked` (default) or `inherited`; recorded in the report and checked by the probe' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l trials -d 'Repeated trials per eval arm, each in a fresh sandbox (default: 1)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l base -d 'Base revision for `--plan`; the comparison point is its merge base with `--head`' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l head -d 'Head revision for `--plan` (default: `HEAD`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l limit -d 'Runs listed per skill for `--history`' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l compare-base -d 'Base revision for `--compare-revisions` (the "before" side)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l compare-head -d 'Head revision for `--compare-revisions` (default: `HEAD`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l agent-model -d 'Model name to record in the run identity for `--agent-cmd` trials. It is a declared label only: the harness never infers a model from a command' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l bless -d 'Re-baseline graders and update pass-rate floor on green run'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l list-skills -d 'List available skills'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l fail-fast -d 'Halt on first failing evaluation'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l dry-run -d 'Perform dry-run evaluation'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l no-lift -d 'Skip the without-skill baseline run (no Skill Lift measured)'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l strict-fixtures -d 'Fail skills whose fixture has dataset-quality gaps (thin cases, no negative out-of-scope case)'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l drift -d 'Read-only drift diagnostics: report missing/duplicate case IDs, broken fixture and grader references, ungraded assertions, grader identity drift and uncovered mapped paths as review signals; run no trials, rewrite nothing, exit 0'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l plan -d 'Plan which evals a committed change affects, read-only: resolve the revisions, match the changed paths against the `[eval-plan]` mappings and report the selected skills. Runs no trial, writes no state, and widens to the full suite whenever the change cannot be bounded'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l history -d 'Read-only history: list the eval runs the harness recorded, with the comparison identity each one was recorded under'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l compare -d 'With `--history`, pair each skill\'s newest run with the newest earlier run recorded under the same identity and report the verdict'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l compare-revisions -d 'Compare two revisions on frozen cases and report per-case regressions. Runs the same case set against clean isolated snapshots of `--compare-base` and `--compare-head`; the caller\'s working tree is never touched'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l root-skill -d 'Also discover a repository-root `SKILL.md` as a product skill alongside the tooling skills under `.agents/skills`. When a root skill exists and no explicit `--skill` is named, only the product skill is graded'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -l root-skill-only -d 'Select only the repository-root `SKILL.md`, ignoring `.agents/skills`'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand eval" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -f -a "install" -d 'Write pre-commit and pre-push hooks into `.git/hooks/`'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -f -a "uninstall" -d 'Remove managed hooks, leaving foreign hook files untouched'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -f -a "status" -d 'Show whether the managed hooks and release binary are present'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -f -a "diff" -d 'Show diff between installed hooks and current templates'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -f -a "guard" -d 'Refuse a commit on a protected branch (run by the pre-commit hook)'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and not __fish_seen_subcommand_from install uninstall status diff guard help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from install" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from install" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from install" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from install" -l force -d 'Overwrite foreign (unmanaged) hook files'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from install" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from install" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from install" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from install" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from uninstall" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from uninstall" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from uninstall" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from uninstall" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from uninstall" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from uninstall" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from uninstall" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from status" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from status" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from status" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from status" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from status" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from status" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from status" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from status" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from diff" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from diff" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from diff" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from diff" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from diff" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from diff" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from diff" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from guard" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from guard" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from guard" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from guard" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from guard" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from guard" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from guard" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from help" -f -a "install" -d 'Write pre-commit and pre-push hooks into `.git/hooks/`'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from help" -f -a "uninstall" -d 'Remove managed hooks, leaving foreign hook files untouched'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from help" -f -a "status" -d 'Show whether the managed hooks and release binary are present'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from help" -f -a "diff" -d 'Show diff between installed hooks and current templates'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from help" -f -a "guard" -d 'Refuse a commit on a protected branch (run by the pre-commit hook)'
complete -c do-harness -n "__fish_do_harness_using_subcommand hook; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -l client-profile -d 'Opt-in client capability profile (JSON). Default diagnostics are unchanged when it is omitted' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -l strict -d 'Strictly enforce warning checks as failures'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -l client-probe -d 'Run the profile\'s pinned observation adapter instead of reading recorded observations. Requires `--client-profile`'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -f -a "pr-policy" -d 'Check repository PR merge policy against configured expectations'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and not __fish_seen_subcommand_from pr-policy help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and __fish_seen_subcommand_from pr-policy" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and __fish_seen_subcommand_from pr-policy" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and __fish_seen_subcommand_from pr-policy" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and __fish_seen_subcommand_from pr-policy" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and __fish_seen_subcommand_from pr-policy" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and __fish_seen_subcommand_from pr-policy" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and __fish_seen_subcommand_from pr-policy" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and __fish_seen_subcommand_from pr-policy" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and __fish_seen_subcommand_from help" -f -a "pr-policy" -d 'Check repository PR merge policy against configured expectations'
complete -c do-harness -n "__fish_do_harness_using_subcommand doctor; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -l sensor -d 'Filter by sensor name' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -l skill -d 'Filter by skill name' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -l since -d 'Filter metrics since a Unix timestamp in seconds' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -l scope -d 'Filter by workstream scope (e.g. `branch:main`, `task:1`, `global`, or `all`). Defaults to the current git branch' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -l task -d 'Filter by task id (equivalent to `--scope task:<ID>`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -l branch -d 'Filter by branch name (equivalent to `--scope branch:<NAME>`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -l all -d 'Aggregate across all workstreams and scopes'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -f -a "pr" -d 'PR-loop measures: time-to-green, pushes per green, waivers, comments, cancelled runs, reruns'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -f -a "tokens" -d 'Agent token usage: read one agent CLI\'s session counters read-only, print the report, and record a metrics event'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and not __fish_seen_subcommand_from pr tokens help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from pr" -l repo -d 'Repository as OWNER/NAME (any repository the caller can read)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from pr" -l since -d 'Window: a duration (`30d`, `12h`, `2w`) or a date (`YYYY-MM-DD`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from pr" -l limit -d 'Maximum pull requests measured, newest first' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from pr" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from pr" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from pr" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from pr" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from pr" -l recompute -d 'Ignore the cached snapshot and refetch'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from pr" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from pr" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from pr" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from pr" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -l source -d 'Which CLI\'s counters to read' -r -f -a "opencode\t'The `OpenCode` session database'
vibe\t'`Vibe` session summary files'"
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -l store -l db -d 'Session store: the `OpenCode` database (default `$XDG_DATA_HOME/opencode/opencode.db`) or the `Vibe` session logs directory (default `$VIBE_HOME/logs/session`)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -l session -d 'Restrict to these session ids (repeatable). Explicit ids work across directories and bypass the limit; every one must exist, or the run fails naming the missing id and writes no event' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -l limit -d 'Cap the number of sessions (default 1, or 20 with --all)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -l directory -d 'Directory to scope the session selection to (default: the current directory). The scope is applied before the newest implicit session is chosen and before the limit, so another project\'s session is never attributed to this one' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -l out -d 'Event file path (default: the dated events directory)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -l all -d 'Report every session in the directory, newest first'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -l report -d 'Print the report only; write no event file'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from tokens" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from help" -f -a "pr" -d 'PR-loop measures: time-to-green, pushes per green, waivers, comments, cancelled runs, reruns'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from help" -f -a "tokens" -d 'Agent token usage: read one agent CLI\'s session counters read-only, print the report, and record a metrics event'
complete -c do-harness -n "__fish_do_harness_using_subcommand metrics; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -l format -d 'Output format' -r -f -a "text\t'Human-readable table'
json\t'Versioned JSON document'
prometheus\t'Prometheus text exposition (v0.0.4) of window aggregates'"
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -l sensor -d 'Filter by sensor name' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -l since -d 'Inclusive window start as a Unix timestamp in seconds' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -l until -d 'Inclusive window end as a Unix timestamp in seconds' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -l scope -d 'Filter by workstream scope (e.g. `branch:main`, `task:1`, `global`, or `all`). Defaults to the current git branch' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -l task -d 'Filter by task id (equivalent to `--scope task:<ID>`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -l branch -d 'Filter by branch name (equivalent to `--scope branch:<NAME>`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -l all -d 'Aggregate across all workstreams and scopes'
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand report" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l evidence -d 'Saved evidence artifact, in attempt order (repeat once per attempt)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l status -d 'Captured `status --format json` snapshot (repeat once per observation)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l out -d 'Write the rendered timeline here; `-` writes to stdout (default: timeline.html for HTML, stdout for JSON)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l format -d 'Output format' -r -f -a "html\t'One self-contained HTML page that opens offline'
json\t'The same timeline as a JSON document'"
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l client -d 'Client namespace the capturing agent identifies itself with' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l session -d 'Caller-chosen session id; resumed runs reuse it' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l set -d 'Signal set to capture (`verify --set <SET>`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l task -d 'Task to attribute the attempt to; recording stays off, so no beat is written' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l capture -d 'Capture one attempt for an explicit agent session instead of rendering'
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand timeline" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and not __fish_seen_subcommand_from new help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and not __fish_seen_subcommand_from new help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and not __fish_seen_subcommand_from new help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and not __fish_seen_subcommand_from new help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and not __fish_seen_subcommand_from new help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and not __fish_seen_subcommand_from new help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and not __fish_seen_subcommand_from new help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and not __fish_seen_subcommand_from new help" -f -a "new" -d 'Add a validated `[[sensors]]` entry to do-harness.toml'
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and not __fish_seen_subcommand_from new help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from new" -l arg -d 'One argv element; repeat once for the program and once per argument' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from new" -l when-changed -d 'Restrict the sensor to changes matching this glob; repeatable' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from new" -l set -d 'Add the sensor to this already-declared signal set' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from new" -l script -d 'Scaffold an executable stub script at this path (never overwrites)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from new" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from new" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from new" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from new" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from new" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from new" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from new" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from help" -f -a "new" -d 'Add a validated `[[sensors]]` entry to do-harness.toml'
complete -c do-harness -n "__fish_do_harness_using_subcommand sensor; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand learn" -l days -d 'Window in days the fires are counted over' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand learn" -l min-fires -d 'Fires a sensor needs to appear in the draft' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand learn" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand learn" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand learn" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand learn" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand learn" -l draft -d 'Draft the steering actions without applying anything (required: `learn` writes nothing)'
complete -c do-harness -n "__fish_do_harness_using_subcommand learn" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand learn" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand learn" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand learn" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand overlap" -l threshold -d 'Cosine similarity at or above which a pair prints as WARN' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand overlap" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand overlap" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand overlap" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand overlap" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand overlap" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand overlap" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand overlap" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand overlap" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand maintenance" -l prune-beats -d 'Delete beats older than this many days (keeps the most recent per task)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand maintenance" -l keep-per-task -d 'Minimum most-recent beats kept per task when pruning' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand maintenance" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand maintenance" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand maintenance" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand maintenance" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand maintenance" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand maintenance" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand maintenance" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l scan-root -d '`--orphans` only: extra directory to scan for orphaned checkouts (repeatable)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l rescue -d '`--orphans` only: directory that receives each removed checkout\'s rescue pack' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l base -d '`--worktrees` only: comparison ref for the landed-work evidence (default `origin/main`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l keep -d 'Build cleanup only: retain the N most recently used eligible build trees' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l worktree -d 'Build cleanup only: restrict to this worktree (repeatable); default: every linked worktree' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l target-dir -d 'Build cleanup only: a redirected build tree to consider alongside `<worktree>/target`' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l worktrees -d 'Checkout pass: reclaim provably-landed worktree checkouts instead of build output (dry run by default; `--apply` acts on landed work)'
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l orphans -d 'Checkout pass: reclaim checkout directories of this repository that the worktree registry no longer lists (dry run by default; `--apply` acts)'
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l apply -d 'Checkout passes only: act on the reported verdicts'
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l unmerged-checkouts -d 'Checkout passes only: also drop the checkouts of clean, local-only branches, keeping every branch ref'
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l include-shared -d 'Build cleanup only: permit a build tree outside the worktree it belongs to'
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l optimistic -d 'Build cleanup only: clean even when the merge proof is unavailable (documented risk)'
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand cleanup" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -f -a "status" -d 'Report the version, the newest reachable release tag, the commits since it, and the bump the policy table derives'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -f -a "next" -d 'The same derivation as `status`, as `--format text` (the default) or `--format json` for a caller that parses instead of reads'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -f -a "eligible" -d 'Report whether a derived bump clears the batch threshold: the gate the release workflow consumes before it opens a proposal'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -f -a "prepare" -d 'Apply a version to every file the `[release]` table declares: the workspace version, dependency pins, package manifests, install pins, and the declared lockfile and generated-artifact steps'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -f -a "self-test" -d 'Hermetic can-fail proofs for the derivation, the batch gate, the version guard, and the sweep: run it in any repository to prove the policy this binary ships still answers that history. Nothing touches the network or the checkout'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -f -a "notes" -d 'Compose, validate, and seed the `GitHub` Release body'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -f -a "journal" -d 'Record and validate the publication journal: one bounded record per stage, scoped to the repository, tag, release commit, run, and attempt'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -f -a "recovery" -d 'Reconcile a journal against the remote state a caller observed, read-only. It names the first unverified stage and never authorizes a publication'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -f -a "scaffold" -d 'Generate this repository\'s release workflow from its own characteristics: the version source, the build targets, and the publish destinations'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and not __fish_seen_subcommand_from status next eligible prepare self-test notes journal recovery scaffold help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from status" -l ref -d 'Revision to derive from' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from status" -l published -d 'Tags that have a published release, comma-separated. A basis tag missing from this list derives `bump=pending-release` and proposes no new version. Absent means "not told", which leaves the derivation as it was' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from status" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from status" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from status" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from status" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from status" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from status" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from status" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from next" -l ref -d 'Revision to derive from' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from next" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from next" -l published -d 'Tags that have a published release, comma-separated' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from next" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from next" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from next" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from next" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from next" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from next" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from next" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from eligible" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from eligible" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from eligible" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from eligible" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from eligible" -l force -d 'Bypass the batch threshold'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from eligible" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from eligible" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from eligible" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from eligible" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from prepare" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from prepare" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from prepare" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from prepare" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from prepare" -l no-lock -d 'Skip the declared lockfile step'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from prepare" -l no-man -d 'Skip the declared generated-artifact step'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from prepare" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from prepare" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from prepare" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from prepare" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from self-test" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from self-test" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from self-test" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from self-test" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from self-test" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from self-test" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from self-test" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from notes" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from notes" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from notes" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from notes" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from notes" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from notes" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from notes" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from notes" -f -a "compose" -d 'Compose the release body: a curated header, the Consumer Impact Matrix, the artifact-version table, and the conventional-commit regrouped changelog. Hermetic: every input is a file'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from notes" -f -a "check" -d 'Fail unless the release body carries the sections a reader needs'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from notes" -f -a "seed" -d 'Write the curated-header stub for one release, byte-identical to the template: the repository\'s `.github/release-notes-template.md` when it exists, otherwise the copy embedded in the binary. An existing file is never overwritten'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from notes" -f -a "self-test" -d 'Hermetic can-fail proofs: composition, regrouping, and every refusal'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from notes" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from journal" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from journal" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from journal" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from journal" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from journal" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from journal" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from journal" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from journal" -f -a "record" -d 'Record one stage, creating the journal when the file does not exist yet. A later record for the same stage replaces the earlier one and never downgrades a verified stage; a failure reason is redacted before it is written'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from journal" -f -a "check" -d 'Validate a journal against the contract and print its summary'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from journal" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from recovery" -l journal -d 'The journal the run recorded. A path that does not exist means "no journal data", which reads as unknown rather than as proof' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from recovery" -l observed -d 'The authoritative remote state, as one JSON observation' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from recovery" -l max-attempts -d 'Attempt bound a retry proposal may not exceed' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from recovery" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from recovery" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from recovery" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from recovery" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from recovery" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from recovery" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from recovery" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from recovery" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -l version-source -d 'The `[release]` kind that holds the version, when detection finds more than one source' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -l target -d 'A build target, repeated to replace the recommended set' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -l publish -d 'A publish destination (`github-release`, `crates-io`, `npm`, `pypi`), repeated to replace the detected set' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -l force -d 'Overwrite a file whose content differs from the generated one. Without it an existing file is reported and left alone'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -l self-test -d 'Hermetic can-fail proofs for detection, rendering, and the write rules. Nothing touches the network or the checkout'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from scaffold" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from help" -f -a "status" -d 'Report the version, the newest reachable release tag, the commits since it, and the bump the policy table derives'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from help" -f -a "next" -d 'The same derivation as `status`, as `--format text` (the default) or `--format json` for a caller that parses instead of reads'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from help" -f -a "eligible" -d 'Report whether a derived bump clears the batch threshold: the gate the release workflow consumes before it opens a proposal'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from help" -f -a "prepare" -d 'Apply a version to every file the `[release]` table declares: the workspace version, dependency pins, package manifests, install pins, and the declared lockfile and generated-artifact steps'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from help" -f -a "self-test" -d 'Hermetic can-fail proofs for the derivation, the batch gate, the version guard, and the sweep: run it in any repository to prove the policy this binary ships still answers that history. Nothing touches the network or the checkout'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from help" -f -a "notes" -d 'Compose, validate, and seed the `GitHub` Release body'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from help" -f -a "journal" -d 'Record and validate the publication journal: one bounded record per stage, scoped to the repository, tag, release commit, run, and attempt'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from help" -f -a "recovery" -d 'Reconcile a journal against the remote state a caller observed, read-only. It names the first unverified stage and never authorizes a publication'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from help" -f -a "scaffold" -d 'Generate this repository\'s release workflow from its own characteristics: the version source, the build targets, and the publish destinations'
complete -c do-harness -n "__fish_do_harness_using_subcommand release; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -f -a "sync" -d 'Compare the generated documentation blocks with the CLI definitions; `--write` rewrites the fixable ones in place'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -f -a "init" -d 'Create the documentation contract an adopting repository does not have: `docs/cli.md` with a marker pair per generated block, the README `cli-commands` region, the rendered `tests/fixtures/cli-contract.json`, and a starter `docs/contracts.toml`. Existing files are never rewritten'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -f -a "links" -d 'Check that every maintained document\'s local links and anchors resolve'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -f -a "examples" -d 'Verify every documented example against its fixture contract'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -f -a "pins" -d 'Check that every documented install pin matches the workspace version'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and not __fish_seen_subcommand_from sync init links examples pins help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from sync" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from sync" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from sync" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from sync" -l check -d 'Compare and report; the default, and the sensor\'s mode'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from sync" -l write -d 'Rewrite the out-of-date blocks in place, then re-verify. Refused while `CI` is set; never inserts or deletes a marker pair'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from sync" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from sync" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from sync" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from sync" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from init" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from init" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from init" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from init" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from init" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from init" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from init" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from links" -l contracts -d 'Policy file (default: `docs/contracts.toml`)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from links" -l mode -d 'Discovery mode: `local` also reads non-ignored untracked files, `ci` reads the index only' -r -f -a "local\t'The index plus non-ignored untracked files: a maintained document is checked before it is staged'
ci\t'The index only'"
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from links" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from links" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from links" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from links" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from links" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from links" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from links" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from examples" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from examples" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from examples" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from examples" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from examples" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from examples" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from examples" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from pins" -l contracts -d 'Policy file (default: `docs/contracts.toml`)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from pins" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from pins" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from pins" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from pins" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from pins" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from pins" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from pins" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from pins" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from help" -f -a "sync" -d 'Compare the generated documentation blocks with the CLI definitions; `--write` rewrites the fixable ones in place'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from help" -f -a "init" -d 'Create the documentation contract an adopting repository does not have: `docs/cli.md` with a marker pair per generated block, the README `cli-commands` region, the rendered `tests/fixtures/cli-contract.json`, and a starter `docs/contracts.toml`. Existing files are never rewritten'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from help" -f -a "links" -d 'Check that every maintained document\'s local links and anchors resolve'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from help" -f -a "examples" -d 'Verify every documented example against its fixture contract'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from help" -f -a "pins" -d 'Check that every documented install pin matches the workspace version'
complete -c do-harness -n "__fish_do_harness_using_subcommand docs; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and not __fish_seen_subcommand_from check help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and not __fish_seen_subcommand_from check help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and not __fish_seen_subcommand_from check help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and not __fish_seen_subcommand_from check help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and not __fish_seen_subcommand_from check help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and not __fish_seen_subcommand_from check help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and not __fish_seen_subcommand_from check help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and not __fish_seen_subcommand_from check help" -f -a "check" -d 'Verify every decision header in `plans/invariants.json` — its required fields, its referenced scripts, and its invariant text'
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and not __fish_seen_subcommand_from check help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and __fish_seen_subcommand_from check" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and __fish_seen_subcommand_from check" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and __fish_seen_subcommand_from check" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and __fish_seen_subcommand_from check" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and __fish_seen_subcommand_from check" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and __fish_seen_subcommand_from check" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and __fish_seen_subcommand_from check" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and __fish_seen_subcommand_from check" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and __fish_seen_subcommand_from help" -f -a "check" -d 'Verify every decision header in `plans/invariants.json` — its required fields, its referenced scripts, and its invariant text'
complete -c do-harness -n "__fish_do_harness_using_subcommand invariants; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand compliance" -l framework -d 'Filter framework (owasp, nist, eu, soc; hyphenated ids accepted)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand compliance" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand compliance" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand compliance" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand compliance" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand compliance" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand compliance" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand compliance" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand compliance" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand audit-chain" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand audit-chain" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand audit-chain" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand audit-chain" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand audit-chain" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand audit-chain" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand audit-chain" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand audit-chain" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand dora" -l days -d 'Rolling window in days (overrides the pinned policy for this run)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand dora" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand dora" -l source -d 'Where the numbers come from' -r -f -a "git\t'Git history only: hermetic, offline, clock-injected'
gh\t'Git history plus opt-in `gh` enrichment (network; never in CI)'"
complete -c do-harness -n "__fish_do_harness_using_subcommand dora" -l now -d 'Measurement clock as Unix seconds (default: system clock)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand dora" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand dora" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand dora" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand dora" -l record -d 'Persist the snapshot into the state database'
complete -c do-harness -n "__fish_do_harness_using_subcommand dora" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand dora" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand dora" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand dora" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand ci-explain" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand ci-explain" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand ci-explain" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand ci-explain" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand ci-explain" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand ci-explain" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand ci-explain" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand ci-explain" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand ci" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand ci" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand ci" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand ci" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand ci" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand ci" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand ci" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand ci" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand completions" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand completions" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand completions" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand completions" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand completions" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand completions" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand completions" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand man" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand man" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand man" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand man" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand man" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand man" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand man" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and not __fish_seen_subcommand_from draft submit auto report help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and not __fish_seen_subcommand_from draft submit auto report help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and not __fish_seen_subcommand_from draft submit auto report help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and not __fish_seen_subcommand_from draft submit auto report help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and not __fish_seen_subcommand_from draft submit auto report help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and not __fish_seen_subcommand_from draft submit auto report help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and not __fish_seen_subcommand_from draft submit auto report help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and not __fish_seen_subcommand_from draft submit auto report help" -f -a "draft" -d 'Generate a local feedback draft from recurring or severe failure evidence'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and not __fish_seen_subcommand_from draft submit auto report help" -f -a "submit" -d 'Explicitly submit a feedback draft'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and not __fish_seen_subcommand_from draft submit auto report help" -f -a "auto" -d 'Fully automated end-to-end feedback generation, deduplication, and submission'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and not __fish_seen_subcommand_from draft submit auto report help" -f -a "report" -d 'File a defect report against the tool\'s own repository'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and not __fish_seen_subcommand_from draft submit auto report help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from draft" -l repo -d 'Target repository (`OWNER/REPO`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from draft" -l days -d 'Historical search window in days (default: 30)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from draft" -l min-fires -d 'Minimum independent attributable fires required (default: 3)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from draft" -l out -d 'Write draft to specific file path' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from draft" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from draft" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from draft" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from draft" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from draft" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from draft" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from draft" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from draft" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from submit" -l draft -d 'Path to the prepared draft JSON file' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from submit" -l repo -d 'Target repository override' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from submit" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from submit" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from submit" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from submit" -l yes -d 'Skip interactive confirmation (unattended mode)'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from submit" -l dry-run -d 'Perform search and preview without creating an issue'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from submit" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from submit" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from submit" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from auto" -l repo -d 'Target repository (`OWNER/REPO`)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from auto" -l days -d 'Historical search window in days (default: 30)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from auto" -l min-fires -d 'Minimum independent attributable fires required (default: 3)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from auto" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from auto" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from auto" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from auto" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from auto" -l dry-run -d 'Perform candidate generation and deduplication search without publishing'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from auto" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from auto" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from auto" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -l repo -d 'Target repository override (default: the tool\'s own repository)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -l error -d 'Failure message to report' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -l log -d 'Log file whose tail is attached to the report' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -l warning -d 'Classify the report as a warning rather than an error'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -l yes -d 'Skip interactive confirmation (unattended mode)'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -l dry-run -d 'Perform search and preview without creating an issue'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from report" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from help" -f -a "draft" -d 'Generate a local feedback draft from recurring or severe failure evidence'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from help" -f -a "submit" -d 'Explicitly submit a feedback draft'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from help" -f -a "auto" -d 'Fully automated end-to-end feedback generation, deduplication, and submission'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from help" -f -a "report" -d 'File a defect report against the tool\'s own repository'
complete -c do-harness -n "__fish_do_harness_using_subcommand feedback; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and not __fish_seen_subcommand_from run status help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and not __fish_seen_subcommand_from run status help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and not __fish_seen_subcommand_from run status help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and not __fish_seen_subcommand_from run status help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and not __fish_seen_subcommand_from run status help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and not __fish_seen_subcommand_from run status help" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and not __fish_seen_subcommand_from run status help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and not __fish_seen_subcommand_from run status help" -f -a "run" -d 'Run an explicitly authorized unattended job from a spec'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and not __fish_seen_subcommand_from run status help" -f -a "status" -d 'Report durable job receipts without running anything'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and not __fish_seen_subcommand_from run status help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from run" -l spec -d 'Job spec (TOML) naming the task, revision, executor, and limits' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from run" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from run" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from run" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from run" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from run" -l resume -d 'Continue an interrupted job with its remaining budget'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from run" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from run" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from run" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from run" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from status" -l id -d 'Job id (default: every recorded job)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from status" -l format -d 'Output format' -r -f -a "text\t'Human-readable text output'
json\t'Machine-readable JSON output'"
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from status" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from status" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from status" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from status" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from status" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from status" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from status" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from help" -f -a "run" -d 'Run an explicitly authorized unattended job from a spec'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from help" -f -a "status" -d 'Report durable job receipts without running anything'
complete -c do-harness -n "__fish_do_harness_using_subcommand job; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and not __fish_seen_subcommand_from run dispose bridge help" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and not __fish_seen_subcommand_from run dispose bridge help" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and not __fish_seen_subcommand_from run dispose bridge help" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and not __fish_seen_subcommand_from run dispose bridge help" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and not __fish_seen_subcommand_from run dispose bridge help" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and not __fish_seen_subcommand_from run dispose bridge help" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and not __fish_seen_subcommand_from run dispose bridge help" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and not __fish_seen_subcommand_from run dispose bridge help" -f -a "run" -d 'Assemble a frozen packet from a design document, launch one fresh reviewer process, and record the sanitized outcome'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and not __fish_seen_subcommand_from run dispose bridge help" -f -a "dispose" -d 'Disposition a recorded finding as confirmed, rejected, or unresolved'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and not __fish_seen_subcommand_from run dispose bridge help" -f -a "bridge" -d 'Act as a host file-handoff reviewer bridge: packet on stdin, findings on stdout. Exit 9 with `capability unavailable` on stderr when no findings file appears within the wait'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and not __fish_seen_subcommand_from run dispose bridge help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l design-doc -d 'Frozen design document (repository-relative path)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l revision -d 'Revision every packet path is pinned to' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l record-out -d 'Write the sanitized record here (canonical JSON)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l review-id -d 'Opaque review identifier (default: record-out file stem)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l packet-out -d 'Write the assembled packet here (canonical JSON)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l objective -d 'The concrete design risk in one or two sentences' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l intended-behavior -d 'Expected observable behavior' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l constraint -d 'Explicit constraint (repeatable)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l proposed-contract -d 'The candidate contract (signatures, schemas, semantics)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l open-question -d 'Open question the author has genuinely not decided (repeatable)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l source-path -d 'Repository-relative source path (repeatable)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l test-path -d 'Repository-relative test path (repeatable)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l doc-path -d 'Repository-relative document path (repeatable)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l reviewer-command-json -d 'Reviewer process argv (JSON string array) that receives the packet on stdin. Explicit opt-in: without it nothing launches and the record says `not_run`' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l parent-marker -d 'Parent-only isolation marker probed in the captured reviewer output; a leaked marker fails the review' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l limit-timeout -d 'Reviewer deadline in seconds (default 300)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l limit-findings -d 'Material-findings cap (default 5)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l limit-output -d 'Reviewer output cap in bytes (default 65536)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l meta -d 'Host/client/model provenance recorded with the record (JSON object)' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from run" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from dispose" -l record -d 'Record file to update' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from dispose" -l finding-id -d 'Finding id to disposition' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from dispose" -l status -d 'Disposition verdict' -r -f -a "confirmed\t'The finding is real; apply the smallest correction through the normal implementation and verification workflow'
rejected\t'The finding does not apply; the note carries the evidence'
unresolved\t'Remains an explicit, recorded decision'"
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from dispose" -l note -d 'Evidence-backed note recorded with the disposition' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from dispose" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from dispose" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from dispose" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from dispose" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from dispose" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from dispose" -s h -l help -d 'Print help (see more with \'--help\')'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from dispose" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from bridge" -l handoff-dir -d 'Handoff directory for `packet.json` and `findings.json`' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from bridge" -l max-wait-s -d 'Seconds to wait for the findings file before reporting the capability unavailable' -r
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from bridge" -l root -d 'Workspace root override (default: walk up from cwd)' -r -f -a "(__fish_complete_directories)"
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from bridge" -l config -d 'Explicit path to do-harness.toml' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from bridge" -l output -d 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)' -r -F
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from bridge" -s q -l quiet -d 'Suppress PASS/WARN verdict lines and the success footer'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from bridge" -l dry-run -d 'Dry run without side effects'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from bridge" -s h -l help -d 'Print help'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from bridge" -s V -l version -d 'Print version'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from help" -f -a "run" -d 'Assemble a frozen packet from a design document, launch one fresh reviewer process, and record the sanitized outcome'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from help" -f -a "dispose" -d 'Disposition a recorded finding as confirmed, rejected, or unresolved'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from help" -f -a "bridge" -d 'Act as a host file-handoff reviewer bridge: packet on stdin, findings on stdout. Exit 9 with `capability unavailable` on stderr when no findings file appears within the wait'
complete -c do-harness -n "__fish_do_harness_using_subcommand design-review; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "version" -d 'Print CLI version information'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "verify" -d 'Run computational sensors'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "migrate" -d 'Migrate do-harness.toml to the current configuration schema'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "list" -d 'List sensor names'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "revalidate" -d 'Report which scenarios, sensors, and checks an observed change invalidates, without running anything'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "explain" -d 'Explain which sensors the current change selects, without running them'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "lint" -d 'Lint the feedforward guides (AGENTS.md and skills) against the sensors'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "status" -d 'Report verification evidence freshness without running sensors'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "sync" -d 'Refresh `origin/main` and reconcile the local `main` branch'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "pr" -d 'Deterministic PR analysis (read-only; works in any git repository)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "skills" -d 'Inspect and select skills by progressive disclosure'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "init-db" -d 'Apply pending database migrations'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "seed" -d 'Seed invariants from plans/invariants.json'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "init" -d 'Scaffold a harness workspace in a target directory'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "setup" -d 'Configure optional web pack dependencies and environment after `init`'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "task" -d 'Inspect and export task state'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "trace" -d 'Record and list interaction traces'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "distill" -d 'Extract a heuristic from a resolved trace into a skill. Review output against the anti-AI-slop checklist (.agents/skills/skill-creator/references/anti_ai_slop.md)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "errors" -d 'Inspect and clear fail-fast error signatures'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "loc" -d 'Report line-of-code state for the 500-LOC invariant'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "split" -d 'Extract a large top-level item into a sibling module'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "helpers" -d 'Run the shipped helper sensors natively (commitlint/deps/audit/magic-numbers)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "eval" -d 'Validate skill structure and benchmark skill evals'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "hook" -d 'Manage git hooks that run `do-harness verify`'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "doctor" -d 'Run diagnostic checks on binary resolution and git hook health'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "metrics" -d 'Report harness trends: sensor stats, strikes, eval pass-rate history'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "report" -d 'Export recorded sensor executions (durations, exit codes, failures)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "timeline" -d 'Render an offline timeline of saved verification attempts (issue #647)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "sensor" -d 'Scaffold and validate a new sensor entry'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "learn" -d 'Draft skill/guide updates from sensors that keep firing (never applies them)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "overlap" -d 'Rank skill pairs by guidance overlap (Tier-2 distinctiveness advisory)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "maintenance" -d 'Prune old beats and compact the state database'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "cleanup" -d 'Reclaim build output, checkout worktrees, or orphaned checkouts'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "release" -d 'Release tooling: derive the next version, compose, validate, and seed the `GitHub` Release body, and record or reconcile the publication journal'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "docs" -d 'Verify the CLI-generated documentation blocks; `--write` rewrites them'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "invariants" -d 'Guard the architecture decision record (`plans/invariants.json`)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "compliance" -d 'Print compliance mapping to OWASP Agentic Top 10, NIST AI RMF, and EU AI Act'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "audit-chain" -d 'Recompute workflow event hash chain and report first divergence'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "dora" -d 'Derive DORA deployment metrics from git history (deterministic, read-only)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "ci-explain" -d 'Explain a CI run\'s failures and cancellations with local repro commands'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "completions" -d 'Generate shell completions'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "man" -d 'Generate man page documentation'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "feedback" -d 'Manage impact-gated feedback and issue proposals'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "job" -d 'Run and inspect explicitly invoked unattended jobs'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "design-review" -d 'Run an opt-in fresh-context design review (works in any git repository)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and not __fish_seen_subcommand_from version verify migrate list revalidate explain lint status sync pr skills init-db seed init setup task trace distill errors loc split helpers eval hook doctor metrics report timeline sensor learn overlap maintenance cleanup release docs invariants compliance audit-chain dora ci-explain completions man feedback job design-review help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from pr" -f -a "no-effect" -d 'Report the prospective merge impact of a PR or revision range'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from pr" -f -a "review" -d 'Emit the semantic residual: changed units evidence could not prove'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from pr" -f -a "ready" -d 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from pr" -f -a "approve-runs" -d 'Approve the held workflow runs of a release pull request; anything outside the release policy (branch, workflow, actor) is listed and left for human review'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from pr" -f -a "checks" -d 'Classify a pull request\'s CI checks and commit statuses; fail closed on unknown'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from pr" -f -a "waivers" -d 'Classify patch-coverage residue: waivable classes and lines needing tests'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from pr" -f -a "disposition" -d 'Record a structured disposition for a review, thread, comment, or finding'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from pr" -f -a "findings" -d 'Collect and classify findings (annotations, code scanning, artifacts) and track issues'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from pr" -f -a "sweep" -d 'Orchestrate a deterministic, sequential PR sweep (read-only by default)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from pr" -f -a "explain" -d 'Explain one operation\'s effective repository rule, read-only and without any `gh` call: `merge` currently resolves `author_policy` only'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from pr" -f -a "update-base" -d 'Update a pull request\'s branch to the latest base without overwriting author work (default is read-only; `--execute` acts only on an authorized own/known-bot head)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from skills" -f -a "suggest" -d 'Rank skills by relevance to a query using metadata only'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from skills" -f -a "drift" -d 'Check manifest-managed shared skills against their pinned digests'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from skills" -f -a "docs" -d 'Check that `docs/skills.md` documents exactly the skills in the tree and that relative links in skill entry points resolve; `--fix` rebuilds the catalog table'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from skills" -f -a "refresh-validator" -d 'Replace only the installed skill-creator structure validator'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from setup" -f -a "web" -d 'Bootstrap the web audit pack: check the playwright/@axe-core/playwright/ lighthouse peer dependencies, install what is missing, and patch `do-harness.toml` with the `WEB_AUDIT_*` environment block'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "ready" -d 'Print the deterministic readiness projection (read-only, #753)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "claim" -d 'Atomically claim a task for one worker (cooperative, opt-in)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "release" -d 'Release the caller\'s own claim with its fencing token'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "recover" -d 'Explicitly recover an abandoned claim; the old token becomes stale'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "claims" -d 'List claims, active first, in stable task order'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "dep" -d 'Manage dependency edges between tasks'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "barrier" -d 'Record an integration barrier receipt after combined predecessor work was verified in the integration checkout'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "export" -d 'Write the task list to plans/tasks.json or specified output'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "import" -d 'Validate plans/tasks.json against the state database'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "list" -d 'Print tasks from the state database'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "show" -d 'Show details for a specific task'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "context" -d 'Assemble a bounded, read-only resume context for a task'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "add" -d 'Add a task in `pending` state'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "advance" -d 'Advance the task\'s subtask pointer'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "done" -d 'Mark a task done once its sensor-gated subtasks have passed'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "fail" -d 'Mark a task failed'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from task" -f -a "remove" -d 'Remove or cancel a task'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from trace" -f -a "add" -d 'Record a trace of an executed command and its resolution'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from trace" -f -a "list" -d 'Print traces for a session'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from trace" -f -a "find" -d 'Find recorded traces by a literal fragment of a command, error, or resolution'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from trace" -f -a "sessions" -d 'List distinct trace session identifiers'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from errors" -f -a "list" -d 'List fail-fast error signatures (prefixed with `sensor:`)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from errors" -f -a "clear" -d 'Clear fail-fast error signatures (`--sensor sensor:<name>`)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from helpers" -f -a "commitlint" -d 'Enforce conventional commits with lowercase subjects (commitlint sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from helpers" -f -a "deps" -d 'Dependency-direction and cargo-deny gate (deps sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from helpers" -f -a "ci-workflow-costs" -d 'Machine-readable CI workflow cost report and baseline validity check (ci-workflow-costs sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from helpers" -f -a "audit" -d '`RustSec` advisory scan via cargo-audit (audit sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from helpers" -f -a "privacy" -d 'Non-placeholder email addresses in the shipped templates, skills, or `AGENTS.md` (privacy sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from helpers" -f -a "promotions" -d 'Coherence gate for recorded `*-promotion` decisions against the shipped guardian-proxy default features (check-promotions sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from helpers" -f -a "untrusted-ingest" -d 'Prove the attacker-controlled ingest skills hold no dynamic-execution sink (untrusted-ingest sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from helpers" -f -a "repo-links" -d 'No shipped surface may name this repository where the current one is meant (repo-links sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from helpers" -f -a "magic-numbers" -d 'Numeric literals that carry meaning must be named constants (magic-numbers sensor)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from hook" -f -a "install" -d 'Write pre-commit and pre-push hooks into `.git/hooks/`'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from hook" -f -a "uninstall" -d 'Remove managed hooks, leaving foreign hook files untouched'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from hook" -f -a "status" -d 'Show whether the managed hooks and release binary are present'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from hook" -f -a "diff" -d 'Show diff between installed hooks and current templates'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from hook" -f -a "guard" -d 'Refuse a commit on a protected branch (run by the pre-commit hook)'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from doctor" -f -a "pr-policy" -d 'Check repository PR merge policy against configured expectations'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from metrics" -f -a "pr" -d 'PR-loop measures: time-to-green, pushes per green, waivers, comments, cancelled runs, reruns'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from metrics" -f -a "tokens" -d 'Agent token usage: read one agent CLI\'s session counters read-only, print the report, and record a metrics event'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from sensor" -f -a "new" -d 'Add a validated `[[sensors]]` entry to do-harness.toml'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from release" -f -a "status" -d 'Report the version, the newest reachable release tag, the commits since it, and the bump the policy table derives'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from release" -f -a "next" -d 'The same derivation as `status`, as `--format text` (the default) or `--format json` for a caller that parses instead of reads'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from release" -f -a "eligible" -d 'Report whether a derived bump clears the batch threshold: the gate the release workflow consumes before it opens a proposal'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from release" -f -a "prepare" -d 'Apply a version to every file the `[release]` table declares: the workspace version, dependency pins, package manifests, install pins, and the declared lockfile and generated-artifact steps'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from release" -f -a "self-test" -d 'Hermetic can-fail proofs for the derivation, the batch gate, the version guard, and the sweep: run it in any repository to prove the policy this binary ships still answers that history. Nothing touches the network or the checkout'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from release" -f -a "notes" -d 'Compose, validate, and seed the `GitHub` Release body'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from release" -f -a "journal" -d 'Record and validate the publication journal: one bounded record per stage, scoped to the repository, tag, release commit, run, and attempt'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from release" -f -a "recovery" -d 'Reconcile a journal against the remote state a caller observed, read-only. It names the first unverified stage and never authorizes a publication'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from release" -f -a "scaffold" -d 'Generate this repository\'s release workflow from its own characteristics: the version source, the build targets, and the publish destinations'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from docs" -f -a "sync" -d 'Compare the generated documentation blocks with the CLI definitions; `--write` rewrites the fixable ones in place'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from docs" -f -a "init" -d 'Create the documentation contract an adopting repository does not have: `docs/cli.md` with a marker pair per generated block, the README `cli-commands` region, the rendered `tests/fixtures/cli-contract.json`, and a starter `docs/contracts.toml`. Existing files are never rewritten'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from docs" -f -a "links" -d 'Check that every maintained document\'s local links and anchors resolve'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from docs" -f -a "examples" -d 'Verify every documented example against its fixture contract'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from docs" -f -a "pins" -d 'Check that every documented install pin matches the workspace version'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from invariants" -f -a "check" -d 'Verify every decision header in `plans/invariants.json` — its required fields, its referenced scripts, and its invariant text'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from feedback" -f -a "draft" -d 'Generate a local feedback draft from recurring or severe failure evidence'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from feedback" -f -a "submit" -d 'Explicitly submit a feedback draft'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from feedback" -f -a "auto" -d 'Fully automated end-to-end feedback generation, deduplication, and submission'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from feedback" -f -a "report" -d 'File a defect report against the tool\'s own repository'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from job" -f -a "run" -d 'Run an explicitly authorized unattended job from a spec'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from job" -f -a "status" -d 'Report durable job receipts without running anything'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from design-review" -f -a "run" -d 'Assemble a frozen packet from a design document, launch one fresh reviewer process, and record the sanitized outcome'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from design-review" -f -a "dispose" -d 'Disposition a recorded finding as confirmed, rejected, or unresolved'
complete -c do-harness -n "__fish_do_harness_using_subcommand help; and __fish_seen_subcommand_from design-review" -f -a "bridge" -d 'Act as a host file-handoff reviewer bridge: packet on stdin, findings on stdout. Exit 9 with `capability unavailable` on stderr when no findings file appears within the wait'
