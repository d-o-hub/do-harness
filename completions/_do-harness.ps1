
using namespace System.Management.Automation
using namespace System.Management.Automation.Language

Register-ArgumentCompleter -Native -CommandName 'do-harness' -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)

    $commandElements = $commandAst.CommandElements
    $command = @(
        'do-harness'
        for ($i = 1; $i -lt $commandElements.Count; $i++) {
            $element = $commandElements[$i]
            if ($element -isnot [StringConstantExpressionAst] -or
                $element.StringConstantType -ne [StringConstantType]::BareWord -or
                $element.Value.StartsWith('-') -or
                $element.Value -eq $wordToComplete) {
                break
        }
        $element.Value
    }) -join ';'

    $completions = @(switch ($command) {
        'do-harness' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('version', 'version', [CompletionResultType]::ParameterValue, 'Print CLI version information')
            [CompletionResult]::new('verify', 'verify', [CompletionResultType]::ParameterValue, 'Run computational sensors')
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Run computational sensors')
            [CompletionResult]::new('migrate', 'migrate', [CompletionResultType]::ParameterValue, 'Migrate do-harness.toml to the current configuration schema')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List sensor names')
            [CompletionResult]::new('ls', 'ls', [CompletionResultType]::ParameterValue, 'List sensor names')
            [CompletionResult]::new('revalidate', 'revalidate', [CompletionResultType]::ParameterValue, 'Report which scenarios, sensors, and checks an observed change invalidates, without running anything')
            [CompletionResult]::new('explain', 'explain', [CompletionResultType]::ParameterValue, 'Explain which sensors the current change selects, without running them')
            [CompletionResult]::new('lint', 'lint', [CompletionResultType]::ParameterValue, 'Lint the feedforward guides (AGENTS.md and skills) against the sensors')
            [CompletionResult]::new('status', 'status', [CompletionResultType]::ParameterValue, 'Report verification evidence freshness without running sensors')
            [CompletionResult]::new('sync', 'sync', [CompletionResultType]::ParameterValue, 'Refresh `origin/main` and reconcile the local `main` branch')
            [CompletionResult]::new('latest-main', 'latest-main', [CompletionResultType]::ParameterValue, 'Refresh `origin/main` and reconcile the local `main` branch')
            [CompletionResult]::new('pr', 'pr', [CompletionResultType]::ParameterValue, 'Deterministic PR analysis (read-only; works in any git repository)')
            [CompletionResult]::new('skills', 'skills', [CompletionResultType]::ParameterValue, 'Inspect and select skills by progressive disclosure')
            [CompletionResult]::new('init-db', 'init-db', [CompletionResultType]::ParameterValue, 'Apply pending database migrations')
            [CompletionResult]::new('seed', 'seed', [CompletionResultType]::ParameterValue, 'Seed invariants from plans/invariants.json')
            [CompletionResult]::new('init', 'init', [CompletionResultType]::ParameterValue, 'Scaffold a harness workspace in a target directory')
            [CompletionResult]::new('setup', 'setup', [CompletionResultType]::ParameterValue, 'Configure optional web pack dependencies and environment after `init`')
            [CompletionResult]::new('task', 'task', [CompletionResultType]::ParameterValue, 'Inspect and export task state')
            [CompletionResult]::new('trace', 'trace', [CompletionResultType]::ParameterValue, 'Record and list interaction traces')
            [CompletionResult]::new('distill', 'distill', [CompletionResultType]::ParameterValue, 'Extract a heuristic from a resolved trace into a skill. Review output against the anti-AI-slop checklist (.agents/skills/skill-creator/references/anti_ai_slop.md)')
            [CompletionResult]::new('errors', 'errors', [CompletionResultType]::ParameterValue, 'Inspect and clear fail-fast error signatures')
            [CompletionResult]::new('loc', 'loc', [CompletionResultType]::ParameterValue, 'Report line-of-code state for the 500-LOC invariant')
            [CompletionResult]::new('split', 'split', [CompletionResultType]::ParameterValue, 'Extract a large top-level item into a sibling module')
            [CompletionResult]::new('helpers', 'helpers', [CompletionResultType]::ParameterValue, 'Run the shipped helper sensors natively (commitlint/deps/audit/magic-numbers)')
            [CompletionResult]::new('eval', 'eval', [CompletionResultType]::ParameterValue, 'Validate skill structure and benchmark skill evals')
            [CompletionResult]::new('hook', 'hook', [CompletionResultType]::ParameterValue, 'Manage git hooks that run `do-harness verify`')
            [CompletionResult]::new('doctor', 'doctor', [CompletionResultType]::ParameterValue, 'Run diagnostic checks on binary resolution and git hook health')
            [CompletionResult]::new('metrics', 'metrics', [CompletionResultType]::ParameterValue, 'Report harness trends: sensor stats, strikes, eval pass-rate history')
            [CompletionResult]::new('report', 'report', [CompletionResultType]::ParameterValue, 'Export recorded sensor executions (durations, exit codes, failures)')
            [CompletionResult]::new('timeline', 'timeline', [CompletionResultType]::ParameterValue, 'Render an offline timeline of saved verification attempts (issue #647)')
            [CompletionResult]::new('sensor', 'sensor', [CompletionResultType]::ParameterValue, 'Scaffold and validate a new sensor entry')
            [CompletionResult]::new('learn', 'learn', [CompletionResultType]::ParameterValue, 'Draft skill/guide updates from sensors that keep firing (never applies them)')
            [CompletionResult]::new('overlap', 'overlap', [CompletionResultType]::ParameterValue, 'Rank skill pairs by guidance overlap (Tier-2 distinctiveness advisory)')
            [CompletionResult]::new('maintenance', 'maintenance', [CompletionResultType]::ParameterValue, 'Prune old beats and compact the state database')
            [CompletionResult]::new('cleanup', 'cleanup', [CompletionResultType]::ParameterValue, 'Reclaim build output, checkout worktrees, or orphaned checkouts')
            [CompletionResult]::new('release', 'release', [CompletionResultType]::ParameterValue, 'Release tooling: derive the next version, compose, validate, and seed the `GitHub` Release body, and record or reconcile the publication journal')
            [CompletionResult]::new('docs', 'docs', [CompletionResultType]::ParameterValue, 'Verify the CLI-generated documentation blocks; `--write` rewrites them')
            [CompletionResult]::new('invariants', 'invariants', [CompletionResultType]::ParameterValue, 'Guard the architecture decision record (`plans/invariants.json`)')
            [CompletionResult]::new('compliance', 'compliance', [CompletionResultType]::ParameterValue, 'Print compliance mapping to OWASP Agentic Top 10, NIST AI RMF, and EU AI Act')
            [CompletionResult]::new('audit-chain', 'audit-chain', [CompletionResultType]::ParameterValue, 'Recompute workflow event hash chain and report first divergence')
            [CompletionResult]::new('dora', 'dora', [CompletionResultType]::ParameterValue, 'Derive DORA deployment metrics from git history (deterministic, read-only)')
            [CompletionResult]::new('ci-explain', 'ci-explain', [CompletionResultType]::ParameterValue, 'Explain a CI run''s failures and cancellations with local repro commands')
            [CompletionResult]::new('ci', 'ci', [CompletionResultType]::ParameterValue, 'Explain a CI run''s failures and cancellations with local repro commands')
            [CompletionResult]::new('completions', 'completions', [CompletionResultType]::ParameterValue, 'Generate shell completions')
            [CompletionResult]::new('man', 'man', [CompletionResultType]::ParameterValue, 'Generate man page documentation')
            [CompletionResult]::new('feedback', 'feedback', [CompletionResultType]::ParameterValue, 'Manage impact-gated feedback and issue proposals')
            [CompletionResult]::new('job', 'job', [CompletionResultType]::ParameterValue, 'Run and inspect explicitly invoked unattended jobs')
            [CompletionResult]::new('design-review', 'design-review', [CompletionResultType]::ParameterValue, 'Run an opt-in fresh-context design review (works in any git repository)')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;version' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;verify' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--set', '--set', [CompletionResultType]::ParameterName, 'Run only the sensors in this development signal set')
            [CompletionResult]::new('--since', '--since', [CompletionResultType]::ParameterName, 'Run only sensors applicable to the committed range `merge-base(<REF>, HEAD)..HEAD`; combine with `--changed` to union committed and uncommitted paths')
            [CompletionResult]::new('--only', '--only', [CompletionResultType]::ParameterName, 'Run only the named sensor (repeatable or comma-separated)')
            [CompletionResult]::new('--exclude', '--exclude', [CompletionResultType]::ParameterName, 'Exclude named sensors from the run')
            [CompletionResult]::new('--jobs', '--jobs', [CompletionResultType]::ParameterName, 'Maximum workspace concurrency with `--workspaces`; otherwise the maximum sensors in flight (overrides `jobs` in do-harness.toml)')
            [CompletionResult]::new('--workspaces', '--workspaces', [CompletionResultType]::ParameterName, 'Select workspace directories or configs matching this root-relative glob')
            [CompletionResult]::new('--unchanged', '--unchanged', [CompletionResultType]::ParameterName, 'Reuse recorded passing beats for sensors whose declared inputs are unchanged: `warn` (default) executes and advises, `skip` reuses without executing (requires --record), `run` always executes')
            [CompletionResult]::new('--task', '--task', [CompletionResultType]::ParameterName, 'Scope records and fail-fast strikes to this task id (or ''global'')')
            [CompletionResult]::new('--evidence', '--evidence', [CompletionResultType]::ParameterName, 'Write a machine-readable evidence artifact to path')
            [CompletionResult]::new('--approver', '--approver', [CompletionResultType]::ParameterName, 'Approver identity recorded with `--bless` (defaults to `DO_HARNESS_APPROVER` or the git user email)')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--fail-fast', '--fail-fast', [CompletionResultType]::ParameterName, 'Halt at the first failing sensor')
            [CompletionResult]::new('--simulate', '--simulate', [CompletionResultType]::ParameterName, 'Print the execution plan and exit without spawning a sensor or writing evidence (a pre-flight for agents and CI cost checks)')
            [CompletionResult]::new('--changed', '--changed', [CompletionResultType]::ParameterName, 'Run only sensors applicable to the working-tree change')
            [CompletionResult]::new('--record', '--record', [CompletionResultType]::ParameterName, 'Persist beats and error signatures into the state database')
            [CompletionResult]::new('--global', '--global', [CompletionResultType]::ParameterName, 'Record unscoped beats in the global namespace')
            [CompletionResult]::new('--strict', '--strict', [CompletionResultType]::ParameterName, 'Enforce strong evidence: exit non-zero on skips or missing timing/exit codes')
            [CompletionResult]::new('--bless', '--bless', [CompletionResultType]::ParameterName, 'Lower or initialize blessed findings baselines from this run (requires --record; a bless never raises a baseline)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;check' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--set', '--set', [CompletionResultType]::ParameterName, 'Run only the sensors in this development signal set')
            [CompletionResult]::new('--since', '--since', [CompletionResultType]::ParameterName, 'Run only sensors applicable to the committed range `merge-base(<REF>, HEAD)..HEAD`; combine with `--changed` to union committed and uncommitted paths')
            [CompletionResult]::new('--only', '--only', [CompletionResultType]::ParameterName, 'Run only the named sensor (repeatable or comma-separated)')
            [CompletionResult]::new('--exclude', '--exclude', [CompletionResultType]::ParameterName, 'Exclude named sensors from the run')
            [CompletionResult]::new('--jobs', '--jobs', [CompletionResultType]::ParameterName, 'Maximum workspace concurrency with `--workspaces`; otherwise the maximum sensors in flight (overrides `jobs` in do-harness.toml)')
            [CompletionResult]::new('--workspaces', '--workspaces', [CompletionResultType]::ParameterName, 'Select workspace directories or configs matching this root-relative glob')
            [CompletionResult]::new('--unchanged', '--unchanged', [CompletionResultType]::ParameterName, 'Reuse recorded passing beats for sensors whose declared inputs are unchanged: `warn` (default) executes and advises, `skip` reuses without executing (requires --record), `run` always executes')
            [CompletionResult]::new('--task', '--task', [CompletionResultType]::ParameterName, 'Scope records and fail-fast strikes to this task id (or ''global'')')
            [CompletionResult]::new('--evidence', '--evidence', [CompletionResultType]::ParameterName, 'Write a machine-readable evidence artifact to path')
            [CompletionResult]::new('--approver', '--approver', [CompletionResultType]::ParameterName, 'Approver identity recorded with `--bless` (defaults to `DO_HARNESS_APPROVER` or the git user email)')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--fail-fast', '--fail-fast', [CompletionResultType]::ParameterName, 'Halt at the first failing sensor')
            [CompletionResult]::new('--simulate', '--simulate', [CompletionResultType]::ParameterName, 'Print the execution plan and exit without spawning a sensor or writing evidence (a pre-flight for agents and CI cost checks)')
            [CompletionResult]::new('--changed', '--changed', [CompletionResultType]::ParameterName, 'Run only sensors applicable to the working-tree change')
            [CompletionResult]::new('--record', '--record', [CompletionResultType]::ParameterName, 'Persist beats and error signatures into the state database')
            [CompletionResult]::new('--global', '--global', [CompletionResultType]::ParameterName, 'Record unscoped beats in the global namespace')
            [CompletionResult]::new('--strict', '--strict', [CompletionResultType]::ParameterName, 'Enforce strong evidence: exit non-zero on skips or missing timing/exit codes')
            [CompletionResult]::new('--bless', '--bless', [CompletionResultType]::ParameterName, 'Lower or initialize blessed findings baselines from this run (requires --record; a bless never raises a baseline)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;migrate' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--diff', '--diff', [CompletionResultType]::ParameterName, 'Preview the required changes without writing (the default)')
            [CompletionResult]::new('--write', '--write', [CompletionResultType]::ParameterName, 'Apply the changes; refuses conflicts it cannot resolve')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;list' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--sets', '--sets', [CompletionResultType]::ParameterName, 'List development signal-set names instead of sensors')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;ls' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--sets', '--sets', [CompletionResultType]::ParameterName, 'List development signal-set names instead of sensors')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;revalidate' {
            [CompletionResult]::new('--set', '--set', [CompletionResultType]::ParameterName, 'Report scope for this development signal set (default: all sensors)')
            [CompletionResult]::new('--input', '--input', [CompletionResultType]::ParameterName, 'Typed revalidation input file (JSON, schema version 1): paths an external trigger observed as changed, and whether that inventory is provably complete')
            [CompletionResult]::new('--since', '--since', [CompletionResultType]::ParameterName, 'Observe the committed range `merge-base(<REF>, HEAD)..HEAD`')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--changed', '--changed', [CompletionResultType]::ParameterName, 'Observe working-tree changes')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;explain' {
            [CompletionResult]::new('--set', '--set', [CompletionResultType]::ParameterName, 'Explain this development signal set (default: all sensors)')
            [CompletionResult]::new('--since', '--since', [CompletionResultType]::ParameterName, 'Select by the committed range `merge-base(<REF>, HEAD)..HEAD`')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--changed', '--changed', [CompletionResultType]::ParameterName, 'Select by working-tree change instead of listing everything')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;lint' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--only', '--only', [CompletionResultType]::ParameterName, 'Report only this check; repeatable. An unknown name is a usage error that lists the valid checks, so this help does not repeat them and cannot drift from the linter''s own table')
            [CompletionResult]::new('--max-warnings', '--max-warnings', [CompletionResultType]::ParameterName, 'Fail when the warning count exceeds this budget')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--strict', '--strict', [CompletionResultType]::ParameterName, 'Fail on any warning (a zero warning budget)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;status' {
            [CompletionResult]::new('--set', '--set', [CompletionResultType]::ParameterName, 'Check evidence for this development signal set')
            [CompletionResult]::new('--evidence', '--evidence', [CompletionResultType]::ParameterName, 'Read evidence from this file instead of the default artifact')
            [CompletionResult]::new('--since', '--since', [CompletionResultType]::ParameterName, 'Require evidence for the committed range `merge-base(<REF>, HEAD)..HEAD`')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;sync' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--switch', '--switch', [CompletionResultType]::ParameterName, 'Check out `main` first when the current branch is clean')
            [CompletionResult]::new('--read-only', '--read-only', [CompletionResultType]::ParameterName, 'Query the advertised `origin/main` without fetching or switching')
            [CompletionResult]::new('--reset-diverged', '--reset-diverged', [CompletionResultType]::ParameterName, 'Back up and hard-reset a diverged `main` onto `origin/main` (implies switching to `main`; refuses a dirty worktree)')
            [CompletionResult]::new('--status', '--status', [CompletionResultType]::ParameterName, 'Include verification evidence freshness (no sensors run)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;latest-main' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--switch', '--switch', [CompletionResultType]::ParameterName, 'Check out `main` first when the current branch is clean')
            [CompletionResult]::new('--read-only', '--read-only', [CompletionResultType]::ParameterName, 'Query the advertised `origin/main` without fetching or switching')
            [CompletionResult]::new('--reset-diverged', '--reset-diverged', [CompletionResultType]::ParameterName, 'Back up and hard-reset a diverged `main` onto `origin/main` (implies switching to `main`; refuses a dirty worktree)')
            [CompletionResult]::new('--status', '--status', [CompletionResultType]::ParameterName, 'Include verification evidence freshness (no sensors run)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('no-effect', 'no-effect', [CompletionResultType]::ParameterValue, 'Report the prospective merge impact of a PR or revision range')
            [CompletionResult]::new('review', 'review', [CompletionResultType]::ParameterValue, 'Emit the semantic residual: changed units evidence could not prove')
            [CompletionResult]::new('ready', 'ready', [CompletionResultType]::ParameterValue, 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations')
            [CompletionResult]::new('readiness', 'readiness', [CompletionResultType]::ParameterValue, 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations')
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations')
            [CompletionResult]::new('approve-runs', 'approve-runs', [CompletionResultType]::ParameterValue, 'Approve the held workflow runs of a release pull request; anything outside the release policy (branch, workflow, actor) is listed and left for human review')
            [CompletionResult]::new('checks', 'checks', [CompletionResultType]::ParameterValue, 'Classify a pull request''s CI checks and commit statuses; fail closed on unknown')
            [CompletionResult]::new('waivers', 'waivers', [CompletionResultType]::ParameterValue, 'Classify patch-coverage residue: waivable classes and lines needing tests')
            [CompletionResult]::new('disposition', 'disposition', [CompletionResultType]::ParameterValue, 'Record a structured disposition for a review, thread, comment, or finding')
            [CompletionResult]::new('findings', 'findings', [CompletionResultType]::ParameterValue, 'Collect and classify findings (annotations, code scanning, artifacts) and track issues')
            [CompletionResult]::new('sweep', 'sweep', [CompletionResultType]::ParameterValue, 'Orchestrate a deterministic, sequential PR sweep (read-only by default)')
            [CompletionResult]::new('explain', 'explain', [CompletionResultType]::ParameterValue, 'Explain one operation''s effective repository rule, read-only and without any `gh` call: `merge` currently resolves `author_policy` only')
            [CompletionResult]::new('update-base', 'update-base', [CompletionResultType]::ParameterValue, 'Update a pull request''s branch to the latest base without overwriting author work (default is read-only; `--execute` acts only on an authorized own/known-bot head)')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;pr;no-effect' {
            [CompletionResult]::new('--base', '--base', [CompletionResultType]::ParameterName, 'Base revision (local mode; requires --head)')
            [CompletionResult]::new('--head', '--head', [CompletionResultType]::ParameterName, 'Head revision (local mode; requires --base)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--no-fetch', '--no-fetch', [CompletionResultType]::ParameterName, 'Do not fetch the commits the proof needs')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;review' {
            [CompletionResult]::new('--base', '--base', [CompletionResultType]::ParameterName, 'Base revision (local mode; requires --head)')
            [CompletionResult]::new('--head', '--head', [CompletionResultType]::ParameterName, 'Head revision (local mode; requires --base)')
            [CompletionResult]::new('--view', '--view', [CompletionResultType]::ParameterName, 'Review payload view')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--recompute', '--recompute', [CompletionResultType]::ParameterName, 'Ignore the cached report and recompute from scratch')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;ready' {
            [CompletionResult]::new('--expected-receipt', '--expected-receipt', [CompletionResultType]::ParameterName, 'Re-validate a previously issued authorization receipt (the full `pr ready --format json` report file). The snapshot is recomputed')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;readiness' {
            [CompletionResult]::new('--expected-receipt', '--expected-receipt', [CompletionResultType]::ParameterName, 'Re-validate a previously issued authorization receipt (the full `pr ready --format json` report file). The snapshot is recomputed')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;check' {
            [CompletionResult]::new('--expected-receipt', '--expected-receipt', [CompletionResultType]::ParameterName, 'Re-validate a previously issued authorization receipt (the full `pr ready --format json` report file). The snapshot is recomputed')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;approve-runs' {
            [CompletionResult]::new('--branch', '--branch', [CompletionResultType]::ParameterName, 'Release branch to approve (must match `release/*`)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'List the runs that would be approved without approving anything')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;checks' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;waivers' {
            [CompletionResult]::new('--base', '--base', [CompletionResultType]::ParameterName, 'Base revision (local mode; requires --head)')
            [CompletionResult]::new('--head', '--head', [CompletionResultType]::ParameterName, 'Head revision (local mode; requires --base)')
            [CompletionResult]::new('--patch', '--patch', [CompletionResultType]::ParameterName, 'Patch file (unified diff) instead of a revision range')
            [CompletionResult]::new('--lcov', '--lcov', [CompletionResultType]::ParameterName, 'Measured lcov report to classify')
            [CompletionResult]::new('--since', '--since', [CompletionResultType]::ParameterName, 'Previous lcov report: also report the changed lines covered since')
            [CompletionResult]::new('--strip-prefix', '--strip-prefix', [CompletionResultType]::ParameterName, 'Prefix stripped from `SF:` paths (a CI checkout path)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format; `text` prints the paste-ready review comment')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;disposition' {
            [CompletionResult]::new('--decision', '--decision', [CompletionResultType]::ParameterName, 'Decision for the item (fixed, non-actionable, or waived)')
            [CompletionResult]::new('--head', '--head', [CompletionResultType]::ParameterName, 'Full head commit SHA to bind the disposition to')
            [CompletionResult]::new('--reason', '--reason', [CompletionResultType]::ParameterName, 'Concrete rationale for the decision')
            [CompletionResult]::new('--evidence', '--evidence', [CompletionResultType]::ParameterName, 'Optional evidence SHA (required if decision is fixed)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;findings' {
            [CompletionResult]::new('--issues', '--issues', [CompletionResultType]::ParameterName, 'Issue creation mode: `plan` (preview only) or `create`')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;sweep' {
            [CompletionResult]::new('--pr', '--pr', [CompletionResultType]::ParameterName, 'Sweep only this pull request number')
            [CompletionResult]::new('--wait', '--wait', [CompletionResultType]::ParameterName, 'Wait bound (seconds) for CI and post-merge verification')
            [CompletionResult]::new('--author-policy', '--author-policy', [CompletionResultType]::ParameterName, 'Who this sweep may merge: `owned` (default) or `owned-or-external-green`. Overrides `[pr] author_policy`')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--all', '--all', [CompletionResultType]::ParameterName, 'Sweep every open pull request')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Read-only inventory and report (the default)')
            [CompletionResult]::new('--execute', '--execute', [CompletionResultType]::ParameterName, 'Authorize owned/bot branch updates and auto-merge disarm')
            [CompletionResult]::new('--merge', '--merge', [CompletionResultType]::ParameterName, 'Also authorize eligible merges and closures (requires --execute)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;explain' {
            [CompletionResult]::new('--author-policy', '--author-policy', [CompletionResultType]::ParameterName, 'Who `pr sweep` may merge: `owned` (default) or `owned-or-external-green`. Overrides `[pr] author_policy`')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;update-base' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--execute', '--execute', [CompletionResultType]::ParameterName, 'Execute the update (default is a read-only report)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;pr;help' {
            [CompletionResult]::new('no-effect', 'no-effect', [CompletionResultType]::ParameterValue, 'Report the prospective merge impact of a PR or revision range')
            [CompletionResult]::new('review', 'review', [CompletionResultType]::ParameterValue, 'Emit the semantic residual: changed units evidence could not prove')
            [CompletionResult]::new('ready', 'ready', [CompletionResultType]::ParameterValue, 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations')
            [CompletionResult]::new('approve-runs', 'approve-runs', [CompletionResultType]::ParameterValue, 'Approve the held workflow runs of a release pull request; anything outside the release policy (branch, workflow, actor) is listed and left for human review')
            [CompletionResult]::new('checks', 'checks', [CompletionResultType]::ParameterValue, 'Classify a pull request''s CI checks and commit statuses; fail closed on unknown')
            [CompletionResult]::new('waivers', 'waivers', [CompletionResultType]::ParameterValue, 'Classify patch-coverage residue: waivable classes and lines needing tests')
            [CompletionResult]::new('disposition', 'disposition', [CompletionResultType]::ParameterValue, 'Record a structured disposition for a review, thread, comment, or finding')
            [CompletionResult]::new('findings', 'findings', [CompletionResultType]::ParameterValue, 'Collect and classify findings (annotations, code scanning, artifacts) and track issues')
            [CompletionResult]::new('sweep', 'sweep', [CompletionResultType]::ParameterValue, 'Orchestrate a deterministic, sequential PR sweep (read-only by default)')
            [CompletionResult]::new('explain', 'explain', [CompletionResultType]::ParameterValue, 'Explain one operation''s effective repository rule, read-only and without any `gh` call: `merge` currently resolves `author_policy` only')
            [CompletionResult]::new('update-base', 'update-base', [CompletionResultType]::ParameterValue, 'Update a pull request''s branch to the latest base without overwriting author work (default is read-only; `--execute` acts only on an authorized own/known-bot head)')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;pr;help;no-effect' {
            break
        }
        'do-harness;pr;help;review' {
            break
        }
        'do-harness;pr;help;ready' {
            break
        }
        'do-harness;pr;help;approve-runs' {
            break
        }
        'do-harness;pr;help;checks' {
            break
        }
        'do-harness;pr;help;waivers' {
            break
        }
        'do-harness;pr;help;disposition' {
            break
        }
        'do-harness;pr;help;findings' {
            break
        }
        'do-harness;pr;help;sweep' {
            break
        }
        'do-harness;pr;help;explain' {
            break
        }
        'do-harness;pr;help;update-base' {
            break
        }
        'do-harness;pr;help;help' {
            break
        }
        'do-harness;skills' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('suggest', 'suggest', [CompletionResultType]::ParameterValue, 'Rank skills by relevance to a query using metadata only')
            [CompletionResult]::new('drift', 'drift', [CompletionResultType]::ParameterValue, 'Check manifest-managed shared skills against their pinned digests')
            [CompletionResult]::new('docs', 'docs', [CompletionResultType]::ParameterValue, 'Check that `docs/skills.md` documents exactly the skills in the tree and that relative links in skill entry points resolve; `--fix` rebuilds the catalog table')
            [CompletionResult]::new('refresh-validator', 'refresh-validator', [CompletionResultType]::ParameterValue, 'Replace only the installed skill-creator structure validator')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;skills;suggest' {
            [CompletionResult]::new('--query', '--query', [CompletionResultType]::ParameterName, 'Task description to match against skill metadata')
            [CompletionResult]::new('--limit', '--limit', [CompletionResultType]::ParameterName, 'Maximum number of candidates to return')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;skills;drift' {
            [CompletionResult]::new('--manifest', '--manifest', [CompletionResultType]::ParameterName, 'Manifest to read; defaults to `.agents/skills-manifest.toml`')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--strict', '--strict', [CompletionResultType]::ParameterName, 'Fail (exit 2) when no manifest exists instead of passing with "nothing to check"')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;skills;docs' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--fix', '--fix', [CompletionResultType]::ParameterName, 'Rebuild the catalog table from skill frontmatter, keeping stated purposes and leaving new rows empty for the author to fill')
            [CompletionResult]::new('--commands', '--commands', [CompletionResultType]::ParameterName, 'Validate documented `do-harness` invocations against the compiled Clap tree. Covers skill files, their referenced examples, and reverse completeness for `docs/cli.md`')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;skills;refresh-validator' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;skills;help' {
            [CompletionResult]::new('suggest', 'suggest', [CompletionResultType]::ParameterValue, 'Rank skills by relevance to a query using metadata only')
            [CompletionResult]::new('drift', 'drift', [CompletionResultType]::ParameterValue, 'Check manifest-managed shared skills against their pinned digests')
            [CompletionResult]::new('docs', 'docs', [CompletionResultType]::ParameterValue, 'Check that `docs/skills.md` documents exactly the skills in the tree and that relative links in skill entry points resolve; `--fix` rebuilds the catalog table')
            [CompletionResult]::new('refresh-validator', 'refresh-validator', [CompletionResultType]::ParameterValue, 'Replace only the installed skill-creator structure validator')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;skills;help;suggest' {
            break
        }
        'do-harness;skills;help;drift' {
            break
        }
        'do-harness;skills;help;docs' {
            break
        }
        'do-harness;skills;help;refresh-validator' {
            break
        }
        'do-harness;skills;help;help' {
            break
        }
        'do-harness;init-db' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--check', '--check', [CompletionResultType]::ParameterName, 'Report pending migrations and exit non-zero when any are pending')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Report pending migrations without applying them (exit 0)')
            [CompletionResult]::new('-y', '-y', [CompletionResultType]::ParameterName, 'Skip the interactive confirmation prompt')
            [CompletionResult]::new('--yes', '--yes', [CompletionResultType]::ParameterName, 'Skip the interactive confirmation prompt')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;seed' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--prune', '--prune', [CompletionResultType]::ParameterName, 'Delete invariants no longer present in plans/invariants.json')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;init' {
            [CompletionResult]::new('--language', '--language', [CompletionResultType]::ParameterName, 'Language pack to scaffold (default: detect from the repository)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--force', '--force', [CompletionResultType]::ParameterName, 'Overwrite existing files')
            [CompletionResult]::new('--no-seed', '--no-seed', [CompletionResultType]::ParameterName, 'Do not seed invariants')
            [CompletionResult]::new('--minimal', '--minimal', [CompletionResultType]::ParameterName, 'Minimal setup without extra skills')
            [CompletionResult]::new('--no-gitignore', '--no-gitignore', [CompletionResultType]::ParameterName, 'Skip creating/modifying .gitignore')
            [CompletionResult]::new('--inspect', '--inspect', [CompletionResultType]::ParameterName, 'Inspect repository and report candidate signals without writing files')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;setup' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('web', 'web', [CompletionResultType]::ParameterValue, 'Bootstrap the web audit pack: check the playwright/@axe-core/playwright/ lighthouse peer dependencies, install what is missing, and patch `do-harness.toml` with the `WEB_AUDIT_*` environment block')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;setup;web' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-y', '-y', [CompletionResultType]::ParameterName, 'Skip the interactive install prompt and install missing dependencies')
            [CompletionResult]::new('--yes', '--yes', [CompletionResultType]::ParameterName, 'Skip the interactive install prompt and install missing dependencies')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;setup;help' {
            [CompletionResult]::new('web', 'web', [CompletionResultType]::ParameterValue, 'Bootstrap the web audit pack: check the playwright/@axe-core/playwright/ lighthouse peer dependencies, install what is missing, and patch `do-harness.toml` with the `WEB_AUDIT_*` environment block')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;setup;help;web' {
            break
        }
        'do-harness;setup;help;help' {
            break
        }
        'do-harness;task' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('ready', 'ready', [CompletionResultType]::ParameterValue, 'Print the deterministic readiness projection (read-only, #753)')
            [CompletionResult]::new('claim', 'claim', [CompletionResultType]::ParameterValue, 'Atomically claim a task for one worker (cooperative, opt-in)')
            [CompletionResult]::new('release', 'release', [CompletionResultType]::ParameterValue, 'Release the caller''s own claim with its fencing token')
            [CompletionResult]::new('recover', 'recover', [CompletionResultType]::ParameterValue, 'Explicitly recover an abandoned claim; the old token becomes stale')
            [CompletionResult]::new('claims', 'claims', [CompletionResultType]::ParameterValue, 'List claims, active first, in stable task order')
            [CompletionResult]::new('dep', 'dep', [CompletionResultType]::ParameterValue, 'Manage dependency edges between tasks')
            [CompletionResult]::new('barrier', 'barrier', [CompletionResultType]::ParameterValue, 'Record an integration barrier receipt after combined predecessor work was verified in the integration checkout')
            [CompletionResult]::new('export', 'export', [CompletionResultType]::ParameterValue, 'Write the task list to plans/tasks.json or specified output')
            [CompletionResult]::new('import', 'import', [CompletionResultType]::ParameterValue, 'Validate plans/tasks.json against the state database')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'Print tasks from the state database')
            [CompletionResult]::new('show', 'show', [CompletionResultType]::ParameterValue, 'Show details for a specific task')
            [CompletionResult]::new('context', 'context', [CompletionResultType]::ParameterValue, 'Assemble a bounded, read-only resume context for a task')
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Add a task in `pending` state')
            [CompletionResult]::new('advance', 'advance', [CompletionResultType]::ParameterValue, 'Advance the task''s subtask pointer')
            [CompletionResult]::new('done', 'done', [CompletionResultType]::ParameterValue, 'Mark a task done once its sensor-gated subtasks have passed')
            [CompletionResult]::new('fail', 'fail', [CompletionResultType]::ParameterValue, 'Mark a task failed')
            [CompletionResult]::new('remove', 'remove', [CompletionResultType]::ParameterValue, 'Remove or cancel a task')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;task;ready' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--revision', '--revision', [CompletionResultType]::ParameterName, 'Integrated revision the barrier evidence must be bound to; defaults to the workspace HEAD')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;claim' {
            [CompletionResult]::new('--owner', '--owner', [CompletionResultType]::ParameterName, 'Opaque worker identity (session id, host, or human-chosen name)')
            [CompletionResult]::new('--scope', '--scope', [CompletionResultType]::ParameterName, 'Declared write scope (path glob). Conservative hint: claims with overlapping or undeclared scopes are refused while another claim is active')
            [CompletionResult]::new('--revision', '--revision', [CompletionResultType]::ParameterName, 'Integrated revision the barrier evidence must be bound to; defaults to the workspace HEAD')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;release' {
            [CompletionResult]::new('--claim', '--claim', [CompletionResultType]::ParameterName, 'Opaque claim token printed by `task claim`')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;recover' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;claims' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;dep' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Declare that a task must not start before another task is done')
            [CompletionResult]::new('remove', 'remove', [CompletionResultType]::ParameterValue, 'Remove a dependency edge')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List every dependency edge in stable order')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;task;dep;add' {
            [CompletionResult]::new('--on', '--on', [CompletionResultType]::ParameterName, 'Predecessor task id')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--barrier', '--barrier', [CompletionResultType]::ParameterName, 'Require an integration barrier receipt: combined predecessor work must be verified in the integration checkout before this task may start or complete')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;dep;remove' {
            [CompletionResult]::new('--on', '--on', [CompletionResultType]::ParameterName, 'Predecessor task id')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;dep;list' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;dep;help' {
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Declare that a task must not start before another task is done')
            [CompletionResult]::new('remove', 'remove', [CompletionResultType]::ParameterValue, 'Remove a dependency edge')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List every dependency edge in stable order')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;task;dep;help;add' {
            break
        }
        'do-harness;task;dep;help;remove' {
            break
        }
        'do-harness;task;dep;help;list' {
            break
        }
        'do-harness;task;dep;help;help' {
            break
        }
        'do-harness;task;barrier' {
            [CompletionResult]::new('--revision', '--revision', [CompletionResultType]::ParameterName, 'Exact integrated revision the verification ran against')
            [CompletionResult]::new('--predecessor', '--predecessor', [CompletionResultType]::ParameterName, 'Accepted predecessor revision, `<task-id>=<revision>`. Repeatable')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;export' {
            [CompletionResult]::new('-o', '-o', [CompletionResultType]::ParameterName, 'Output file path or - for stdout')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Output file path or - for stdout')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format (json/text)')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--stdout', '--stdout', [CompletionResultType]::ParameterName, 'Write directly to stdout instead of file')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;import' {
            [CompletionResult]::new('--file', '--file', [CompletionResultType]::ParameterName, 'Snapshot file (defaults to plans/tasks.json under the root)')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--check', '--check', [CompletionResultType]::ParameterName, 'Exit non-zero when the snapshot and database drift')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;list' {
            [CompletionResult]::new('--status', '--status', [CompletionResultType]::ParameterName, 'Filter tasks by status (pending, `in_progress`, completed, failed)')
            [CompletionResult]::new('--method', '--method', [CompletionResultType]::ParameterName, 'Filter tasks by method name')
            [CompletionResult]::new('--parent', '--parent', [CompletionResultType]::ParameterName, 'Filter tasks by parent ID')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;show' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;context' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--max-bytes', '--max-bytes', [CompletionResultType]::ParameterName, 'Maximum rendered bytes; task identity and the next action always survive, so a very small budget is a floor, not a truncation')
            [CompletionResult]::new('--dispatch-check', '--dispatch-check', [CompletionResultType]::ParameterName, 'Opt-in obsolete-assignment detection (#744): compare the task''s declared paths at a planning revision against a target revision. Format: `<planning-sha>:<target-sha>:<path1,path2,...>`. Read-only; only exact evidence still valid at the target justifies a skip')
            [CompletionResult]::new('--prior-context', '--prior-context', [CompletionResultType]::ParameterName, 'Opt-in incremental skill context (#890): a prior context scope (repository, task, worktree, policy) the caller still holds. Unchanged skill references are omitted; changed or unknown ones are always included. Format: `<repo>:<task-id>:<worktree>:<policy>`')
            [CompletionResult]::new('--advisory-file', '--advisory-file', [CompletionResultType]::ParameterName, 'Opt-in advisory recommendation fixture (#890): a local JSON file with `scope` and `hint` fields. Advisory provenance is shown separately; suggestions are never executed')
            [CompletionResult]::new('--peer-summary', '--peer-summary', [CompletionResultType]::ParameterName, 'Opt-in peer findings summary (#890 optional): a local JSON file with redacted peer findings. Detail reads are caller-requested')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;add' {
            [CompletionResult]::new('--method', '--method', [CompletionResultType]::ParameterName, 'Name of HTN method defined in plans/methods.json')
            [CompletionResult]::new('--parent', '--parent', [CompletionResultType]::ParameterName, 'Parent task id')
            [CompletionResult]::new('--precondition', '--precondition', [CompletionResultType]::ParameterName, 'Recorded precondition guard')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;advance' {
            [CompletionResult]::new('--claim', '--claim', [CompletionResultType]::ParameterName, 'Claim token; required when the task is actively claimed')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Perform dry run without state changes')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;done' {
            [CompletionResult]::new('--claim', '--claim', [CompletionResultType]::ParameterName, 'Claim token; required when the task is actively claimed')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Perform dry run without state changes')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;fail' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;remove' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;task;help' {
            [CompletionResult]::new('ready', 'ready', [CompletionResultType]::ParameterValue, 'Print the deterministic readiness projection (read-only, #753)')
            [CompletionResult]::new('claim', 'claim', [CompletionResultType]::ParameterValue, 'Atomically claim a task for one worker (cooperative, opt-in)')
            [CompletionResult]::new('release', 'release', [CompletionResultType]::ParameterValue, 'Release the caller''s own claim with its fencing token')
            [CompletionResult]::new('recover', 'recover', [CompletionResultType]::ParameterValue, 'Explicitly recover an abandoned claim; the old token becomes stale')
            [CompletionResult]::new('claims', 'claims', [CompletionResultType]::ParameterValue, 'List claims, active first, in stable task order')
            [CompletionResult]::new('dep', 'dep', [CompletionResultType]::ParameterValue, 'Manage dependency edges between tasks')
            [CompletionResult]::new('barrier', 'barrier', [CompletionResultType]::ParameterValue, 'Record an integration barrier receipt after combined predecessor work was verified in the integration checkout')
            [CompletionResult]::new('export', 'export', [CompletionResultType]::ParameterValue, 'Write the task list to plans/tasks.json or specified output')
            [CompletionResult]::new('import', 'import', [CompletionResultType]::ParameterValue, 'Validate plans/tasks.json against the state database')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'Print tasks from the state database')
            [CompletionResult]::new('show', 'show', [CompletionResultType]::ParameterValue, 'Show details for a specific task')
            [CompletionResult]::new('context', 'context', [CompletionResultType]::ParameterValue, 'Assemble a bounded, read-only resume context for a task')
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Add a task in `pending` state')
            [CompletionResult]::new('advance', 'advance', [CompletionResultType]::ParameterValue, 'Advance the task''s subtask pointer')
            [CompletionResult]::new('done', 'done', [CompletionResultType]::ParameterValue, 'Mark a task done once its sensor-gated subtasks have passed')
            [CompletionResult]::new('fail', 'fail', [CompletionResultType]::ParameterValue, 'Mark a task failed')
            [CompletionResult]::new('remove', 'remove', [CompletionResultType]::ParameterValue, 'Remove or cancel a task')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;task;help;ready' {
            break
        }
        'do-harness;task;help;claim' {
            break
        }
        'do-harness;task;help;release' {
            break
        }
        'do-harness;task;help;recover' {
            break
        }
        'do-harness;task;help;claims' {
            break
        }
        'do-harness;task;help;dep' {
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Declare that a task must not start before another task is done')
            [CompletionResult]::new('remove', 'remove', [CompletionResultType]::ParameterValue, 'Remove a dependency edge')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List every dependency edge in stable order')
            break
        }
        'do-harness;task;help;dep;add' {
            break
        }
        'do-harness;task;help;dep;remove' {
            break
        }
        'do-harness;task;help;dep;list' {
            break
        }
        'do-harness;task;help;barrier' {
            break
        }
        'do-harness;task;help;export' {
            break
        }
        'do-harness;task;help;import' {
            break
        }
        'do-harness;task;help;list' {
            break
        }
        'do-harness;task;help;show' {
            break
        }
        'do-harness;task;help;context' {
            break
        }
        'do-harness;task;help;add' {
            break
        }
        'do-harness;task;help;advance' {
            break
        }
        'do-harness;task;help;done' {
            break
        }
        'do-harness;task;help;fail' {
            break
        }
        'do-harness;task;help;remove' {
            break
        }
        'do-harness;task;help;help' {
            break
        }
        'do-harness;trace' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Record a trace of an executed command and its resolution')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'Print traces for a session')
            [CompletionResult]::new('find', 'find', [CompletionResultType]::ParameterValue, 'Find recorded traces by a literal fragment of a command, error, or resolution')
            [CompletionResult]::new('sessions', 'sessions', [CompletionResultType]::ParameterValue, 'List distinct trace session identifiers')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;trace;add' {
            [CompletionResult]::new('--session', '--session', [CompletionResultType]::ParameterName, 'Session identifier grouping related traces')
            [CompletionResult]::new('--task', '--task', [CompletionResultType]::ParameterName, 'Owning task id')
            [CompletionResult]::new('--command', '--command', [CompletionResultType]::ParameterName, 'The command that was executed')
            [CompletionResult]::new('--error-diff', '--error-diff', [CompletionResultType]::ParameterName, 'Error diff or failure output captured')
            [CompletionResult]::new('--resolution-steps', '--resolution-steps', [CompletionResultType]::ParameterName, 'Steps taken to resolve the failure')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;trace;list' {
            [CompletionResult]::new('--session', '--session', [CompletionResultType]::ParameterName, 'Session identifier')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;trace;find' {
            [CompletionResult]::new('--query', '--query', [CompletionResultType]::ParameterName, 'Literal text to match; `%` and `_` are matched literally')
            [CompletionResult]::new('--limit', '--limit', [CompletionResultType]::ParameterName, 'Maximum number of matches')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;trace;sessions' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;trace;help' {
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Record a trace of an executed command and its resolution')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'Print traces for a session')
            [CompletionResult]::new('find', 'find', [CompletionResultType]::ParameterValue, 'Find recorded traces by a literal fragment of a command, error, or resolution')
            [CompletionResult]::new('sessions', 'sessions', [CompletionResultType]::ParameterValue, 'List distinct trace session identifiers')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;trace;help;add' {
            break
        }
        'do-harness;trace;help;list' {
            break
        }
        'do-harness;trace;help;find' {
            break
        }
        'do-harness;trace;help;sessions' {
            break
        }
        'do-harness;trace;help;help' {
            break
        }
        'do-harness;distill' {
            [CompletionResult]::new('--skill', '--skill', [CompletionResultType]::ParameterName, 'Skill the heuristic belongs to')
            [CompletionResult]::new('--pattern', '--pattern', [CompletionResultType]::ParameterName, 'Generalized pattern to record')
            [CompletionResult]::new('--description', '--description', [CompletionResultType]::ParameterName, 'When the pattern applies')
            [CompletionResult]::new('--from-trace', '--from-trace', [CompletionResultType]::ParameterName, 'Source trace id; required as evidence of a resolved fix')
            [CompletionResult]::new('--min-strikes', '--min-strikes', [CompletionResultType]::ParameterName, 'Strike count at or above which a signature sculpts a scaffold (default: the fail-fast threshold)')
            [CompletionResult]::new('--task', '--task', [CompletionResultType]::ParameterName, 'Scope strike lookup to this task id')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--from-strikes', '--from-strikes', [CompletionResultType]::ParameterName, 'Generate a starter skill scaffold from recorded sensor strikes (AGENTS.md §6 steering loop) instead of distilling from a trace')
            [CompletionResult]::new('--to-fixture', '--to-fixture', [CompletionResultType]::ParameterName, 'Raise the skill''s pass-rate bar after this recovery (review ticks anti-AI-slop checklist first)')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Perform dry run without modifying skill files')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;errors' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List fail-fast error signatures (prefixed with `sensor:`)')
            [CompletionResult]::new('clear', 'clear', [CompletionResultType]::ParameterValue, 'Clear fail-fast error signatures (`--sensor sensor:<name>`)')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;errors;list' {
            [CompletionResult]::new('--task', '--task', [CompletionResultType]::ParameterName, 'Scope to one task id')
            [CompletionResult]::new('--scope', '--scope', [CompletionResultType]::ParameterName, 'Filter by workstream scope (`branch:<name>`, `task:<id>`, `global`, or `all` for every workstream)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;errors;clear' {
            [CompletionResult]::new('--sensor', '--sensor', [CompletionResultType]::ParameterName, 'Only clear this signature key (e.g. `sensor:<name>`)')
            [CompletionResult]::new('--task', '--task', [CompletionResultType]::ParameterName, 'Only clear signatures for this task id')
            [CompletionResult]::new('--scope', '--scope', [CompletionResultType]::ParameterName, 'Only clear signatures for this workstream scope (`branch:<name>`, `task:<id>`, `global`, or `all` for every workstream)')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--force', '--force', [CompletionResultType]::ParameterName, 'Allow clearing every workstream without a filter')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Perform dry run without clearing')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;errors;help' {
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List fail-fast error signatures (prefixed with `sensor:`)')
            [CompletionResult]::new('clear', 'clear', [CompletionResultType]::ParameterValue, 'Clear fail-fast error signatures (`--sensor sensor:<name>`)')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;errors;help;list' {
            break
        }
        'do-harness;errors;help;clear' {
            break
        }
        'do-harness;errors;help;help' {
            break
        }
        'do-harness;loc' {
            [CompletionResult]::new('--dir', '--dir', [CompletionResultType]::ParameterName, 'Scan directory, relative to workspace root (repeatable or comma-separated)')
            [CompletionResult]::new('--ext', '--ext', [CompletionResultType]::ParameterName, 'Scan extension (repeatable or comma-separated, e.g. rs, ts, tsx)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--test-globs', '--test-globs', [CompletionResultType]::ParameterName, 'Glob for a file the ceiling does not gate (repeatable or comma-separated). Defaults to the conventional test paths (`tests/**`, `**/tests/**`, `**/*_test.*`, `**/*_tests.*`, `**/tests.*`); pass an empty value to gate every measured file')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--warn', '--warn', [CompletionResultType]::ParameterName, 'Show only files at or above the 450-line decomposition threshold')
            [CompletionResult]::new('--strict', '--strict', [CompletionResultType]::ParameterName, 'Fail (exit 1) when any measured file exceeds the 500-line ceiling, or when the resolved scope matches no file at all. This is the gate the `loc` sensor runs; without it the command only reports')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;split' {
            [CompletionResult]::new('--target', '--target', [CompletionResultType]::ParameterName, 'Name the sibling module instead of deriving it from the item')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Print the plan without writing files')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;helpers' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('commitlint', 'commitlint', [CompletionResultType]::ParameterValue, 'Enforce conventional commits with lowercase subjects (commitlint sensor)')
            [CompletionResult]::new('deps', 'deps', [CompletionResultType]::ParameterValue, 'Dependency-direction and cargo-deny gate (deps sensor)')
            [CompletionResult]::new('ci-workflow-costs', 'ci-workflow-costs', [CompletionResultType]::ParameterValue, 'Machine-readable CI workflow cost report and baseline validity check (ci-workflow-costs sensor)')
            [CompletionResult]::new('audit', 'audit', [CompletionResultType]::ParameterValue, '`RustSec` advisory scan via cargo-audit (audit sensor)')
            [CompletionResult]::new('privacy', 'privacy', [CompletionResultType]::ParameterValue, 'Non-placeholder email addresses in the shipped templates, skills, or `AGENTS.md` (privacy sensor)')
            [CompletionResult]::new('promotions', 'promotions', [CompletionResultType]::ParameterValue, 'Coherence gate for recorded `*-promotion` decisions against the shipped guardian-proxy default features (check-promotions sensor)')
            [CompletionResult]::new('untrusted-ingest', 'untrusted-ingest', [CompletionResultType]::ParameterValue, 'Prove the attacker-controlled ingest skills hold no dynamic-execution sink (untrusted-ingest sensor)')
            [CompletionResult]::new('repo-links', 'repo-links', [CompletionResultType]::ParameterValue, 'No shipped surface may name this repository where the current one is meant (repo-links sensor)')
            [CompletionResult]::new('magic-numbers', 'magic-numbers', [CompletionResultType]::ParameterValue, 'Numeric literals that carry meaning must be named constants (magic-numbers sensor)')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;helpers;commitlint' {
            [CompletionResult]::new('--message', '--message', [CompletionResultType]::ParameterName, 'Lint the single subject in FILE (git commit-msg hook)')
            [CompletionResult]::new('--count', '--count', [CompletionResultType]::ParameterName, 'History window size (default 1; env: `DO_HARNESS_COMMITLINT_COUNT`)')
            [CompletionResult]::new('--range', '--range', [CompletionResultType]::ParameterName, 'Lint every subject in a git rev-list range')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;helpers;deps' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;helpers;ci-workflow-costs' {
            [CompletionResult]::new('--baseline', '--baseline', [CompletionResultType]::ParameterName, 'Baseline metrics dataset (default: `plans/ci-workflow-costs.json` under the workspace root)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--check', '--check', [CompletionResultType]::ParameterName, 'Validate the dataset and print the verdict instead of the report')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;helpers;audit' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;helpers;privacy' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;helpers;promotions' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;helpers;untrusted-ingest' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;helpers;repo-links' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--self-test', '--self-test', [CompletionResultType]::ParameterName, 'Prove both directions over a synthetic tree instead of scanning')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;helpers;magic-numbers' {
            [CompletionResult]::new('--limit', '--limit', [CompletionResultType]::ParameterName, 'Findings printed before the count; `0` prints every finding')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;helpers;help' {
            [CompletionResult]::new('commitlint', 'commitlint', [CompletionResultType]::ParameterValue, 'Enforce conventional commits with lowercase subjects (commitlint sensor)')
            [CompletionResult]::new('deps', 'deps', [CompletionResultType]::ParameterValue, 'Dependency-direction and cargo-deny gate (deps sensor)')
            [CompletionResult]::new('ci-workflow-costs', 'ci-workflow-costs', [CompletionResultType]::ParameterValue, 'Machine-readable CI workflow cost report and baseline validity check (ci-workflow-costs sensor)')
            [CompletionResult]::new('audit', 'audit', [CompletionResultType]::ParameterValue, '`RustSec` advisory scan via cargo-audit (audit sensor)')
            [CompletionResult]::new('privacy', 'privacy', [CompletionResultType]::ParameterValue, 'Non-placeholder email addresses in the shipped templates, skills, or `AGENTS.md` (privacy sensor)')
            [CompletionResult]::new('promotions', 'promotions', [CompletionResultType]::ParameterValue, 'Coherence gate for recorded `*-promotion` decisions against the shipped guardian-proxy default features (check-promotions sensor)')
            [CompletionResult]::new('untrusted-ingest', 'untrusted-ingest', [CompletionResultType]::ParameterValue, 'Prove the attacker-controlled ingest skills hold no dynamic-execution sink (untrusted-ingest sensor)')
            [CompletionResult]::new('repo-links', 'repo-links', [CompletionResultType]::ParameterValue, 'No shipped surface may name this repository where the current one is meant (repo-links sensor)')
            [CompletionResult]::new('magic-numbers', 'magic-numbers', [CompletionResultType]::ParameterValue, 'Numeric literals that carry meaning must be named constants (magic-numbers sensor)')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;helpers;help;commitlint' {
            break
        }
        'do-harness;helpers;help;deps' {
            break
        }
        'do-harness;helpers;help;ci-workflow-costs' {
            break
        }
        'do-harness;helpers;help;audit' {
            break
        }
        'do-harness;helpers;help;privacy' {
            break
        }
        'do-harness;helpers;help;promotions' {
            break
        }
        'do-harness;helpers;help;untrusted-ingest' {
            break
        }
        'do-harness;helpers;help;repo-links' {
            break
        }
        'do-harness;helpers;help;magic-numbers' {
            break
        }
        'do-harness;helpers;help;help' {
            break
        }
        'do-harness;eval' {
            [CompletionResult]::new('--skill', '--skill', [CompletionResultType]::ParameterName, 'Restrict evaluation to this skill directory name')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--approver', '--approver', [CompletionResultType]::ParameterName, 'Approver identity recorded with `--bless` (defaults to `DO_HARNESS_APPROVER` or the git user email)')
            [CompletionResult]::new('--agent-cmd', '--agent-cmd', [CompletionResultType]::ParameterName, 'Run once per eval case instead of the deterministic walkthrough. cwd is the sandbox root; the prompt is in `$DO_HARNESS_PROMPT` and on stdin. Captured output is redacted and bounded; stdout is saved to `agent_stdout.txt` for assertions')
            [CompletionResult]::new('--agent-timeout', '--agent-timeout', [CompletionResultType]::ParameterName, 'Kill an agent run after this many seconds')
            [CompletionResult]::new('--agent-env', '--agent-env', [CompletionResultType]::ParameterName, 'Pass NAME from the caller''s environment into agent trials (repeatable). Unnamed inherited variables are scrubbed and HOME starts fresh per trial')
            [CompletionResult]::new('--agent-executor', '--agent-executor', [CompletionResultType]::ParameterName, 'Verify an external isolation mechanism (a container/VM wrapper) before any trial runs; a template with {cmd} (the agent command) and optional {root} (the sandbox path). A failed probe refuses the run instead of falling back to trusted-local')
            [CompletionResult]::new('--agent-network', '--agent-network', [CompletionResultType]::ParameterName, 'Declared network reach of isolated trials: `blocked` (default) or `inherited`; recorded in the report and checked by the probe')
            [CompletionResult]::new('--trials', '--trials', [CompletionResultType]::ParameterName, 'Repeated trials per eval arm, each in a fresh sandbox (default: 1)')
            [CompletionResult]::new('--base', '--base', [CompletionResultType]::ParameterName, 'Base revision for `--plan`; the comparison point is its merge base with `--head`')
            [CompletionResult]::new('--head', '--head', [CompletionResultType]::ParameterName, 'Head revision for `--plan` (default: `HEAD`)')
            [CompletionResult]::new('--limit', '--limit', [CompletionResultType]::ParameterName, 'Runs listed per skill for `--history`')
            [CompletionResult]::new('--compare-base', '--compare-base', [CompletionResultType]::ParameterName, 'Base revision for `--compare-revisions` (the "before" side)')
            [CompletionResult]::new('--compare-head', '--compare-head', [CompletionResultType]::ParameterName, 'Head revision for `--compare-revisions` (default: `HEAD`)')
            [CompletionResult]::new('--agent-model', '--agent-model', [CompletionResultType]::ParameterName, 'Model name to record in the run identity for `--agent-cmd` trials. It is a declared label only: the harness never infers a model from a command')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--bless', '--bless', [CompletionResultType]::ParameterName, 'Re-baseline graders and update pass-rate floor on green run')
            [CompletionResult]::new('--list-skills', '--list-skills', [CompletionResultType]::ParameterName, 'List available skills')
            [CompletionResult]::new('--fail-fast', '--fail-fast', [CompletionResultType]::ParameterName, 'Halt on first failing evaluation')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Perform dry-run evaluation')
            [CompletionResult]::new('--no-lift', '--no-lift', [CompletionResultType]::ParameterName, 'Skip the without-skill baseline run (no Skill Lift measured)')
            [CompletionResult]::new('--strict-fixtures', '--strict-fixtures', [CompletionResultType]::ParameterName, 'Fail skills whose fixture has dataset-quality gaps (thin cases, no negative out-of-scope case)')
            [CompletionResult]::new('--drift', '--drift', [CompletionResultType]::ParameterName, 'Read-only drift diagnostics: report missing/duplicate case IDs, broken fixture and grader references, ungraded assertions, grader identity drift and uncovered mapped paths as review signals; run no trials, rewrite nothing, exit 0')
            [CompletionResult]::new('--plan', '--plan', [CompletionResultType]::ParameterName, 'Plan which evals a committed change affects, read-only: resolve the revisions, match the changed paths against the `[eval-plan]` mappings and report the selected skills. Runs no trial, writes no state, and widens to the full suite whenever the change cannot be bounded')
            [CompletionResult]::new('--history', '--history', [CompletionResultType]::ParameterName, 'Read-only history: list the eval runs the harness recorded, with the comparison identity each one was recorded under')
            [CompletionResult]::new('--compare', '--compare', [CompletionResultType]::ParameterName, 'With `--history`, pair each skill''s newest run with the newest earlier run recorded under the same identity and report the verdict')
            [CompletionResult]::new('--compare-revisions', '--compare-revisions', [CompletionResultType]::ParameterName, 'Compare two revisions on frozen cases and report per-case regressions. Runs the same case set against clean isolated snapshots of `--compare-base` and `--compare-head`; the caller''s working tree is never touched')
            [CompletionResult]::new('--root-skill', '--root-skill', [CompletionResultType]::ParameterName, 'Also discover a repository-root `SKILL.md` as a product skill alongside the tooling skills under `.agents/skills`. When a root skill exists and no explicit `--skill` is named, only the product skill is graded')
            [CompletionResult]::new('--root-skill-only', '--root-skill-only', [CompletionResultType]::ParameterName, 'Select only the repository-root `SKILL.md`, ignoring `.agents/skills`')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;hook' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('install', 'install', [CompletionResultType]::ParameterValue, 'Write pre-commit and pre-push hooks into `.git/hooks/`')
            [CompletionResult]::new('uninstall', 'uninstall', [CompletionResultType]::ParameterValue, 'Remove managed hooks, leaving foreign hook files untouched')
            [CompletionResult]::new('status', 'status', [CompletionResultType]::ParameterValue, 'Show whether the managed hooks and release binary are present')
            [CompletionResult]::new('diff', 'diff', [CompletionResultType]::ParameterValue, 'Show diff between installed hooks and current templates')
            [CompletionResult]::new('guard', 'guard', [CompletionResultType]::ParameterValue, 'Refuse a commit on a protected branch (run by the pre-commit hook)')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;hook;install' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--force', '--force', [CompletionResultType]::ParameterName, 'Overwrite foreign (unmanaged) hook files')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;hook;uninstall' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;hook;status' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;hook;diff' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;hook;guard' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;hook;help' {
            [CompletionResult]::new('install', 'install', [CompletionResultType]::ParameterValue, 'Write pre-commit and pre-push hooks into `.git/hooks/`')
            [CompletionResult]::new('uninstall', 'uninstall', [CompletionResultType]::ParameterValue, 'Remove managed hooks, leaving foreign hook files untouched')
            [CompletionResult]::new('status', 'status', [CompletionResultType]::ParameterValue, 'Show whether the managed hooks and release binary are present')
            [CompletionResult]::new('diff', 'diff', [CompletionResultType]::ParameterValue, 'Show diff between installed hooks and current templates')
            [CompletionResult]::new('guard', 'guard', [CompletionResultType]::ParameterValue, 'Refuse a commit on a protected branch (run by the pre-commit hook)')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;hook;help;install' {
            break
        }
        'do-harness;hook;help;uninstall' {
            break
        }
        'do-harness;hook;help;status' {
            break
        }
        'do-harness;hook;help;diff' {
            break
        }
        'do-harness;hook;help;guard' {
            break
        }
        'do-harness;hook;help;help' {
            break
        }
        'do-harness;doctor' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--client-profile', '--client-profile', [CompletionResultType]::ParameterName, 'Opt-in client capability profile (JSON). Default diagnostics are unchanged when it is omitted')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--strict', '--strict', [CompletionResultType]::ParameterName, 'Strictly enforce warning checks as failures')
            [CompletionResult]::new('--client-probe', '--client-probe', [CompletionResultType]::ParameterName, 'Run the profile''s pinned observation adapter instead of reading recorded observations. Requires `--client-profile`')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('pr-policy', 'pr-policy', [CompletionResultType]::ParameterValue, 'Check repository PR merge policy against configured expectations')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;doctor;pr-policy' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;doctor;help' {
            [CompletionResult]::new('pr-policy', 'pr-policy', [CompletionResultType]::ParameterValue, 'Check repository PR merge policy against configured expectations')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;doctor;help;pr-policy' {
            break
        }
        'do-harness;doctor;help;help' {
            break
        }
        'do-harness;metrics' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--sensor', '--sensor', [CompletionResultType]::ParameterName, 'Filter by sensor name')
            [CompletionResult]::new('--skill', '--skill', [CompletionResultType]::ParameterName, 'Filter by skill name')
            [CompletionResult]::new('--since', '--since', [CompletionResultType]::ParameterName, 'Filter metrics since a Unix timestamp in seconds')
            [CompletionResult]::new('--scope', '--scope', [CompletionResultType]::ParameterName, 'Filter by workstream scope (e.g. `branch:main`, `task:1`, `global`, or `all`). Defaults to the current git branch')
            [CompletionResult]::new('--task', '--task', [CompletionResultType]::ParameterName, 'Filter by task id (equivalent to `--scope task:<ID>`)')
            [CompletionResult]::new('--branch', '--branch', [CompletionResultType]::ParameterName, 'Filter by branch name (equivalent to `--scope branch:<NAME>`)')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--all', '--all', [CompletionResultType]::ParameterName, 'Aggregate across all workstreams and scopes')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('pr', 'pr', [CompletionResultType]::ParameterValue, 'PR-loop measures: time-to-green, pushes per green, waivers, comments, cancelled runs, reruns')
            [CompletionResult]::new('tokens', 'tokens', [CompletionResultType]::ParameterValue, 'Agent token usage: read one agent CLI''s session counters read-only, print the report, and record a metrics event')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;metrics;pr' {
            [CompletionResult]::new('--repo', '--repo', [CompletionResultType]::ParameterName, 'Repository as OWNER/NAME (any repository the caller can read)')
            [CompletionResult]::new('--since', '--since', [CompletionResultType]::ParameterName, 'Window: a duration (`30d`, `12h`, `2w`) or a date (`YYYY-MM-DD`)')
            [CompletionResult]::new('--limit', '--limit', [CompletionResultType]::ParameterName, 'Maximum pull requests measured, newest first')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--recompute', '--recompute', [CompletionResultType]::ParameterName, 'Ignore the cached snapshot and refetch')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;metrics;tokens' {
            [CompletionResult]::new('--source', '--source', [CompletionResultType]::ParameterName, 'Which CLI''s counters to read')
            [CompletionResult]::new('--store', '--store', [CompletionResultType]::ParameterName, 'Session store: the `OpenCode` database (default `$XDG_DATA_HOME/opencode/opencode.db`) or the `Vibe` session logs directory (default `$VIBE_HOME/logs/session`)')
            [CompletionResult]::new('--db', '--db', [CompletionResultType]::ParameterName, 'Session store: the `OpenCode` database (default `$XDG_DATA_HOME/opencode/opencode.db`) or the `Vibe` session logs directory (default `$VIBE_HOME/logs/session`)')
            [CompletionResult]::new('--session', '--session', [CompletionResultType]::ParameterName, 'Restrict to these session ids (repeatable). Explicit ids work across directories and bypass the limit; every one must exist, or the run fails naming the missing id and writes no event')
            [CompletionResult]::new('--limit', '--limit', [CompletionResultType]::ParameterName, 'Cap the number of sessions (default 1, or 20 with --all)')
            [CompletionResult]::new('--directory', '--directory', [CompletionResultType]::ParameterName, 'Directory to scope the session selection to (default: the current directory). The scope is applied before the newest implicit session is chosen and before the limit, so another project''s session is never attributed to this one')
            [CompletionResult]::new('--out', '--out', [CompletionResultType]::ParameterName, 'Event file path (default: the dated events directory)')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--all', '--all', [CompletionResultType]::ParameterName, 'Report every session in the directory, newest first')
            [CompletionResult]::new('--report', '--report', [CompletionResultType]::ParameterName, 'Print the report only; write no event file')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;metrics;help' {
            [CompletionResult]::new('pr', 'pr', [CompletionResultType]::ParameterValue, 'PR-loop measures: time-to-green, pushes per green, waivers, comments, cancelled runs, reruns')
            [CompletionResult]::new('tokens', 'tokens', [CompletionResultType]::ParameterValue, 'Agent token usage: read one agent CLI''s session counters read-only, print the report, and record a metrics event')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;metrics;help;pr' {
            break
        }
        'do-harness;metrics;help;tokens' {
            break
        }
        'do-harness;metrics;help;help' {
            break
        }
        'do-harness;report' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--sensor', '--sensor', [CompletionResultType]::ParameterName, 'Filter by sensor name')
            [CompletionResult]::new('--since', '--since', [CompletionResultType]::ParameterName, 'Inclusive window start as a Unix timestamp in seconds')
            [CompletionResult]::new('--until', '--until', [CompletionResultType]::ParameterName, 'Inclusive window end as a Unix timestamp in seconds')
            [CompletionResult]::new('--scope', '--scope', [CompletionResultType]::ParameterName, 'Filter by workstream scope (e.g. `branch:main`, `task:1`, `global`, or `all`). Defaults to the current git branch')
            [CompletionResult]::new('--task', '--task', [CompletionResultType]::ParameterName, 'Filter by task id (equivalent to `--scope task:<ID>`)')
            [CompletionResult]::new('--branch', '--branch', [CompletionResultType]::ParameterName, 'Filter by branch name (equivalent to `--scope branch:<NAME>`)')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--all', '--all', [CompletionResultType]::ParameterName, 'Aggregate across all workstreams and scopes')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;timeline' {
            [CompletionResult]::new('--evidence', '--evidence', [CompletionResultType]::ParameterName, 'Saved evidence artifact, in attempt order (repeat once per attempt)')
            [CompletionResult]::new('--status', '--status', [CompletionResultType]::ParameterName, 'Captured `status --format json` snapshot (repeat once per observation)')
            [CompletionResult]::new('--out', '--out', [CompletionResultType]::ParameterName, 'Write the rendered timeline here; `-` writes to stdout (default: timeline.html for HTML, stdout for JSON)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--client', '--client', [CompletionResultType]::ParameterName, 'Client namespace the capturing agent identifies itself with')
            [CompletionResult]::new('--session', '--session', [CompletionResultType]::ParameterName, 'Caller-chosen session id; resumed runs reuse it')
            [CompletionResult]::new('--set', '--set', [CompletionResultType]::ParameterName, 'Signal set to capture (`verify --set <SET>`)')
            [CompletionResult]::new('--task', '--task', [CompletionResultType]::ParameterName, 'Task to attribute the attempt to; recording stays off, so no beat is written')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--capture', '--capture', [CompletionResultType]::ParameterName, 'Capture one attempt for an explicit agent session instead of rendering')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;sensor' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('new', 'new', [CompletionResultType]::ParameterValue, 'Add a validated `[[sensors]]` entry to do-harness.toml')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;sensor;new' {
            [CompletionResult]::new('--arg', '--arg', [CompletionResultType]::ParameterName, 'One argv element; repeat once for the program and once per argument')
            [CompletionResult]::new('--when-changed', '--when-changed', [CompletionResultType]::ParameterName, 'Restrict the sensor to changes matching this glob; repeatable')
            [CompletionResult]::new('--set', '--set', [CompletionResultType]::ParameterName, 'Add the sensor to this already-declared signal set')
            [CompletionResult]::new('--script', '--script', [CompletionResultType]::ParameterName, 'Scaffold an executable stub script at this path (never overwrites)')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;sensor;help' {
            [CompletionResult]::new('new', 'new', [CompletionResultType]::ParameterValue, 'Add a validated `[[sensors]]` entry to do-harness.toml')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;sensor;help;new' {
            break
        }
        'do-harness;sensor;help;help' {
            break
        }
        'do-harness;learn' {
            [CompletionResult]::new('--days', '--days', [CompletionResultType]::ParameterName, 'Window in days the fires are counted over')
            [CompletionResult]::new('--min-fires', '--min-fires', [CompletionResultType]::ParameterName, 'Fires a sensor needs to appear in the draft')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--draft', '--draft', [CompletionResultType]::ParameterName, 'Draft the steering actions without applying anything (required: `learn` writes nothing)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;overlap' {
            [CompletionResult]::new('--threshold', '--threshold', [CompletionResultType]::ParameterName, 'Cosine similarity at or above which a pair prints as WARN')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;maintenance' {
            [CompletionResult]::new('--prune-beats', '--prune-beats', [CompletionResultType]::ParameterName, 'Delete beats older than this many days (keeps the most recent per task)')
            [CompletionResult]::new('--keep-per-task', '--keep-per-task', [CompletionResultType]::ParameterName, 'Minimum most-recent beats kept per task when pruning')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;cleanup' {
            [CompletionResult]::new('--scan-root', '--scan-root', [CompletionResultType]::ParameterName, '`--orphans` only: extra directory to scan for orphaned checkouts (repeatable)')
            [CompletionResult]::new('--rescue', '--rescue', [CompletionResultType]::ParameterName, '`--orphans` only: directory that receives each removed checkout''s rescue pack')
            [CompletionResult]::new('--base', '--base', [CompletionResultType]::ParameterName, '`--worktrees` only: comparison ref for the landed-work evidence (default `origin/main`)')
            [CompletionResult]::new('--keep', '--keep', [CompletionResultType]::ParameterName, 'Build cleanup only: retain the N most recently used eligible build trees')
            [CompletionResult]::new('--worktree', '--worktree', [CompletionResultType]::ParameterName, 'Build cleanup only: restrict to this worktree (repeatable); default: every linked worktree')
            [CompletionResult]::new('--target-dir', '--target-dir', [CompletionResultType]::ParameterName, 'Build cleanup only: a redirected build tree to consider alongside `<worktree>/target`')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--worktrees', '--worktrees', [CompletionResultType]::ParameterName, 'Checkout pass: reclaim provably-landed worktree checkouts instead of build output (dry run by default; `--apply` acts on landed work)')
            [CompletionResult]::new('--orphans', '--orphans', [CompletionResultType]::ParameterName, 'Checkout pass: reclaim checkout directories of this repository that the worktree registry no longer lists (dry run by default; `--apply` acts)')
            [CompletionResult]::new('--apply', '--apply', [CompletionResultType]::ParameterName, 'Checkout passes only: act on the reported verdicts')
            [CompletionResult]::new('--unmerged-checkouts', '--unmerged-checkouts', [CompletionResultType]::ParameterName, 'Checkout passes only: also drop the checkouts of clean, local-only branches, keeping every branch ref')
            [CompletionResult]::new('--include-shared', '--include-shared', [CompletionResultType]::ParameterName, 'Build cleanup only: permit a build tree outside the worktree it belongs to')
            [CompletionResult]::new('--optimistic', '--optimistic', [CompletionResultType]::ParameterName, 'Build cleanup only: clean even when the merge proof is unavailable (documented risk)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('status', 'status', [CompletionResultType]::ParameterValue, 'Report the version, the newest reachable release tag, the commits since it, and the bump the policy table derives')
            [CompletionResult]::new('next', 'next', [CompletionResultType]::ParameterValue, 'The same derivation as `status`, as `--format text` (the default) or `--format json` for a caller that parses instead of reads')
            [CompletionResult]::new('eligible', 'eligible', [CompletionResultType]::ParameterValue, 'Report whether a derived bump clears the batch threshold: the gate the release workflow consumes before it opens a proposal')
            [CompletionResult]::new('prepare', 'prepare', [CompletionResultType]::ParameterValue, 'Apply a version to every file the `[release]` table declares: the workspace version, dependency pins, package manifests, install pins, and the declared lockfile and generated-artifact steps')
            [CompletionResult]::new('self-test', 'self-test', [CompletionResultType]::ParameterValue, 'Hermetic can-fail proofs for the derivation, the batch gate, the version guard, and the sweep: run it in any repository to prove the policy this binary ships still answers that history. Nothing touches the network or the checkout')
            [CompletionResult]::new('notes', 'notes', [CompletionResultType]::ParameterValue, 'Compose, validate, and seed the `GitHub` Release body')
            [CompletionResult]::new('journal', 'journal', [CompletionResultType]::ParameterValue, 'Record and validate the publication journal: one bounded record per stage, scoped to the repository, tag, release commit, run, and attempt')
            [CompletionResult]::new('recovery', 'recovery', [CompletionResultType]::ParameterValue, 'Reconcile a journal against the remote state a caller observed, read-only. It names the first unverified stage and never authorizes a publication')
            [CompletionResult]::new('scaffold', 'scaffold', [CompletionResultType]::ParameterValue, 'Generate this repository''s release workflow from its own characteristics: the version source, the build targets, and the publish destinations')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;release;status' {
            [CompletionResult]::new('--ref', '--ref', [CompletionResultType]::ParameterName, 'Revision to derive from')
            [CompletionResult]::new('--published', '--published', [CompletionResultType]::ParameterName, 'Tags that have a published release, comma-separated. A basis tag missing from this list derives `bump=pending-release` and proposes no new version. Absent means "not told", which leaves the derivation as it was')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;next' {
            [CompletionResult]::new('--ref', '--ref', [CompletionResultType]::ParameterName, 'Revision to derive from')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--published', '--published', [CompletionResultType]::ParameterName, 'Tags that have a published release, comma-separated')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;eligible' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--force', '--force', [CompletionResultType]::ParameterName, 'Bypass the batch threshold')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;prepare' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--no-lock', '--no-lock', [CompletionResultType]::ParameterName, 'Skip the declared lockfile step')
            [CompletionResult]::new('--no-man', '--no-man', [CompletionResultType]::ParameterName, 'Skip the declared generated-artifact step')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;self-test' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;notes' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('compose', 'compose', [CompletionResultType]::ParameterValue, 'Compose the release body: a curated header, the Consumer Impact Matrix, the artifact-version table, and the conventional-commit regrouped changelog. Hermetic: every input is a file')
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Fail unless the release body carries the sections a reader needs')
            [CompletionResult]::new('seed', 'seed', [CompletionResultType]::ParameterValue, 'Write the curated-header stub for one release, byte-identical to the template: the repository''s `.github/release-notes-template.md` when it exists, otherwise the copy embedded in the binary. An existing file is never overwritten')
            [CompletionResult]::new('self-test', 'self-test', [CompletionResultType]::ParameterValue, 'Hermetic can-fail proofs: composition, regrouping, and every refusal')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;release;notes;compose' {
            [CompletionResult]::new('--tag', '--tag', [CompletionResultType]::ParameterName, 'Release tag (e.g. `v1.2.3`)')
            [CompletionResult]::new('--generated', '--generated', [CompletionResultType]::ParameterName, '`GitHub`''s generated release notes for the range')
            [CompletionResult]::new('--out', '--out', [CompletionResultType]::ParameterName, 'Composed output file')
            [CompletionResult]::new('--curated', '--curated', [CompletionResultType]::ParameterName, 'Curated header (default: `docs/releases/<tag>.md`, then `.github/release-notes-template.md`, then the embedded template)')
            [CompletionResult]::new('--impact', '--impact', [CompletionResultType]::ParameterName, 'Consumer Impact Matrix section, heading included')
            [CompletionResult]::new('--artifacts', '--artifacts', [CompletionResultType]::ParameterName, 'Artifact-version rows as a JSON array of `{ "name": ..., "version": ... }`')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;notes;check' {
            [CompletionResult]::new('--tag', '--tag', [CompletionResultType]::ParameterName, 'Release tag (e.g. `v1.2.3`)')
            [CompletionResult]::new('--file', '--file', [CompletionResultType]::ParameterName, 'Composed release notes to validate')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;notes;seed' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;notes;self-test' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;notes;help' {
            [CompletionResult]::new('compose', 'compose', [CompletionResultType]::ParameterValue, 'Compose the release body: a curated header, the Consumer Impact Matrix, the artifact-version table, and the conventional-commit regrouped changelog. Hermetic: every input is a file')
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Fail unless the release body carries the sections a reader needs')
            [CompletionResult]::new('seed', 'seed', [CompletionResultType]::ParameterValue, 'Write the curated-header stub for one release, byte-identical to the template: the repository''s `.github/release-notes-template.md` when it exists, otherwise the copy embedded in the binary. An existing file is never overwritten')
            [CompletionResult]::new('self-test', 'self-test', [CompletionResultType]::ParameterValue, 'Hermetic can-fail proofs: composition, regrouping, and every refusal')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;release;notes;help;compose' {
            break
        }
        'do-harness;release;notes;help;check' {
            break
        }
        'do-harness;release;notes;help;seed' {
            break
        }
        'do-harness;release;notes;help;self-test' {
            break
        }
        'do-harness;release;notes;help;help' {
            break
        }
        'do-harness;release;journal' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('record', 'record', [CompletionResultType]::ParameterValue, 'Record one stage, creating the journal when the file does not exist yet. A later record for the same stage replaces the earlier one and never downgrades a verified stage; a failure reason is redacted before it is written')
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Validate a journal against the contract and print its summary')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;release;journal;record' {
            [CompletionResult]::new('--file', '--file', [CompletionResultType]::ParameterName, 'Journal file to create or update')
            [CompletionResult]::new('--stage', '--stage', [CompletionResultType]::ParameterName, 'The stage this record describes')
            [CompletionResult]::new('--status', '--status', [CompletionResultType]::ParameterName, 'What the run observed about the stage')
            [CompletionResult]::new('--repository', '--repository', [CompletionResultType]::ParameterName, '`owner/repo` the release belongs to. Required when the journal is new; a different value than the existing journal carries is refused')
            [CompletionResult]::new('--tag', '--tag', [CompletionResultType]::ParameterName, 'Release tag. Required when the journal is new')
            [CompletionResult]::new('--sha', '--sha', [CompletionResultType]::ParameterName, 'Resolved release commit. Required when the journal is new')
            [CompletionResult]::new('--run', '--run', [CompletionResultType]::ParameterName, 'Workflow run that recorded the journal')
            [CompletionResult]::new('--attempt', '--attempt', [CompletionResultType]::ParameterName, 'Attempt number within that run (default: 1 for a new journal, the recorded attempt for an existing one)')
            [CompletionResult]::new('--mode', '--mode', [CompletionResultType]::ParameterName, 'How the run was triggered. Required when the journal is new: a dry run is a mode, never a footnote')
            [CompletionResult]::new('--expected', '--expected', [CompletionResultType]::ParameterName, 'An identity the stage is expected to produce, as `KEY=VALUE`. Repeatable, bounded to 12 per stage')
            [CompletionResult]::new('--digest', '--digest', [CompletionResultType]::ParameterName, 'A digest the stage produced, as `ARTIFACT=SHA256`. Repeatable, bounded to 12 per stage')
            [CompletionResult]::new('--evidence', '--evidence', [CompletionResultType]::ParameterName, 'What the stage observed, as `KEY=VALUE`. Repeatable')
            [CompletionResult]::new('--reason', '--reason', [CompletionResultType]::ParameterName, 'Why the stage failed or was skipped; secrets are redacted')
            [CompletionResult]::new('--started-at', '--started-at', [CompletionResultType]::ParameterName, 'When the stage started, RFC 3339 UTC')
            [CompletionResult]::new('--finished-at', '--finished-at', [CompletionResultType]::ParameterName, 'When the stage ended, RFC 3339 UTC')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;journal;check' {
            [CompletionResult]::new('--file', '--file', [CompletionResultType]::ParameterName, 'Journal file to validate')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format: `json` prints the whole journal')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;journal;help' {
            [CompletionResult]::new('record', 'record', [CompletionResultType]::ParameterValue, 'Record one stage, creating the journal when the file does not exist yet. A later record for the same stage replaces the earlier one and never downgrades a verified stage; a failure reason is redacted before it is written')
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Validate a journal against the contract and print its summary')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;release;journal;help;record' {
            break
        }
        'do-harness;release;journal;help;check' {
            break
        }
        'do-harness;release;journal;help;help' {
            break
        }
        'do-harness;release;recovery' {
            [CompletionResult]::new('--journal', '--journal', [CompletionResultType]::ParameterName, 'The journal the run recorded. A path that does not exist means "no journal data", which reads as unknown rather than as proof')
            [CompletionResult]::new('--observed', '--observed', [CompletionResultType]::ParameterName, 'The authoritative remote state, as one JSON observation')
            [CompletionResult]::new('--max-attempts', '--max-attempts', [CompletionResultType]::ParameterName, 'Attempt bound a retry proposal may not exceed')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;scaffold' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--version-source', '--version-source', [CompletionResultType]::ParameterName, 'The `[release]` kind that holds the version, when detection finds more than one source')
            [CompletionResult]::new('--target', '--target', [CompletionResultType]::ParameterName, 'A build target, repeated to replace the recommended set')
            [CompletionResult]::new('--publish', '--publish', [CompletionResultType]::ParameterName, 'A publish destination (`github-release`, `crates-io`, `npm`, `pypi`), repeated to replace the detected set')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--force', '--force', [CompletionResultType]::ParameterName, 'Overwrite a file whose content differs from the generated one. Without it an existing file is reported and left alone')
            [CompletionResult]::new('--self-test', '--self-test', [CompletionResultType]::ParameterName, 'Hermetic can-fail proofs for detection, rendering, and the write rules. Nothing touches the network or the checkout')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;release;help' {
            [CompletionResult]::new('status', 'status', [CompletionResultType]::ParameterValue, 'Report the version, the newest reachable release tag, the commits since it, and the bump the policy table derives')
            [CompletionResult]::new('next', 'next', [CompletionResultType]::ParameterValue, 'The same derivation as `status`, as `--format text` (the default) or `--format json` for a caller that parses instead of reads')
            [CompletionResult]::new('eligible', 'eligible', [CompletionResultType]::ParameterValue, 'Report whether a derived bump clears the batch threshold: the gate the release workflow consumes before it opens a proposal')
            [CompletionResult]::new('prepare', 'prepare', [CompletionResultType]::ParameterValue, 'Apply a version to every file the `[release]` table declares: the workspace version, dependency pins, package manifests, install pins, and the declared lockfile and generated-artifact steps')
            [CompletionResult]::new('self-test', 'self-test', [CompletionResultType]::ParameterValue, 'Hermetic can-fail proofs for the derivation, the batch gate, the version guard, and the sweep: run it in any repository to prove the policy this binary ships still answers that history. Nothing touches the network or the checkout')
            [CompletionResult]::new('notes', 'notes', [CompletionResultType]::ParameterValue, 'Compose, validate, and seed the `GitHub` Release body')
            [CompletionResult]::new('journal', 'journal', [CompletionResultType]::ParameterValue, 'Record and validate the publication journal: one bounded record per stage, scoped to the repository, tag, release commit, run, and attempt')
            [CompletionResult]::new('recovery', 'recovery', [CompletionResultType]::ParameterValue, 'Reconcile a journal against the remote state a caller observed, read-only. It names the first unverified stage and never authorizes a publication')
            [CompletionResult]::new('scaffold', 'scaffold', [CompletionResultType]::ParameterValue, 'Generate this repository''s release workflow from its own characteristics: the version source, the build targets, and the publish destinations')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;release;help;status' {
            break
        }
        'do-harness;release;help;next' {
            break
        }
        'do-harness;release;help;eligible' {
            break
        }
        'do-harness;release;help;prepare' {
            break
        }
        'do-harness;release;help;self-test' {
            break
        }
        'do-harness;release;help;notes' {
            [CompletionResult]::new('compose', 'compose', [CompletionResultType]::ParameterValue, 'Compose the release body: a curated header, the Consumer Impact Matrix, the artifact-version table, and the conventional-commit regrouped changelog. Hermetic: every input is a file')
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Fail unless the release body carries the sections a reader needs')
            [CompletionResult]::new('seed', 'seed', [CompletionResultType]::ParameterValue, 'Write the curated-header stub for one release, byte-identical to the template: the repository''s `.github/release-notes-template.md` when it exists, otherwise the copy embedded in the binary. An existing file is never overwritten')
            [CompletionResult]::new('self-test', 'self-test', [CompletionResultType]::ParameterValue, 'Hermetic can-fail proofs: composition, regrouping, and every refusal')
            break
        }
        'do-harness;release;help;notes;compose' {
            break
        }
        'do-harness;release;help;notes;check' {
            break
        }
        'do-harness;release;help;notes;seed' {
            break
        }
        'do-harness;release;help;notes;self-test' {
            break
        }
        'do-harness;release;help;journal' {
            [CompletionResult]::new('record', 'record', [CompletionResultType]::ParameterValue, 'Record one stage, creating the journal when the file does not exist yet. A later record for the same stage replaces the earlier one and never downgrades a verified stage; a failure reason is redacted before it is written')
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Validate a journal against the contract and print its summary')
            break
        }
        'do-harness;release;help;journal;record' {
            break
        }
        'do-harness;release;help;journal;check' {
            break
        }
        'do-harness;release;help;recovery' {
            break
        }
        'do-harness;release;help;scaffold' {
            break
        }
        'do-harness;release;help;help' {
            break
        }
        'do-harness;docs' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('sync', 'sync', [CompletionResultType]::ParameterValue, 'Compare the generated documentation blocks with the CLI definitions; `--write` rewrites the fixable ones in place')
            [CompletionResult]::new('init', 'init', [CompletionResultType]::ParameterValue, 'Create the documentation contract an adopting repository does not have: `docs/cli.md` with a marker pair per generated block, the README `cli-commands` region, the rendered `tests/fixtures/cli-contract.json`, and a starter `docs/contracts.toml`. Existing files are never rewritten')
            [CompletionResult]::new('links', 'links', [CompletionResultType]::ParameterValue, 'Check that every maintained document''s local links and anchors resolve')
            [CompletionResult]::new('examples', 'examples', [CompletionResultType]::ParameterValue, 'Verify every documented example against its fixture contract')
            [CompletionResult]::new('pins', 'pins', [CompletionResultType]::ParameterValue, 'Check that every documented install pin matches the workspace version')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;docs;sync' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--check', '--check', [CompletionResultType]::ParameterName, 'Compare and report; the default, and the sensor''s mode')
            [CompletionResult]::new('--write', '--write', [CompletionResultType]::ParameterName, 'Rewrite the out-of-date blocks in place, then re-verify. Refused while `CI` is set; never inserts or deletes a marker pair')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;docs;init' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;docs;links' {
            [CompletionResult]::new('--contracts', '--contracts', [CompletionResultType]::ParameterName, 'Policy file (default: `docs/contracts.toml`)')
            [CompletionResult]::new('--mode', '--mode', [CompletionResultType]::ParameterName, 'Discovery mode: `local` also reads non-ignored untracked files, `ci` reads the index only')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;docs;examples' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;docs;pins' {
            [CompletionResult]::new('--contracts', '--contracts', [CompletionResultType]::ParameterName, 'Policy file (default: `docs/contracts.toml`)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;docs;help' {
            [CompletionResult]::new('sync', 'sync', [CompletionResultType]::ParameterValue, 'Compare the generated documentation blocks with the CLI definitions; `--write` rewrites the fixable ones in place')
            [CompletionResult]::new('init', 'init', [CompletionResultType]::ParameterValue, 'Create the documentation contract an adopting repository does not have: `docs/cli.md` with a marker pair per generated block, the README `cli-commands` region, the rendered `tests/fixtures/cli-contract.json`, and a starter `docs/contracts.toml`. Existing files are never rewritten')
            [CompletionResult]::new('links', 'links', [CompletionResultType]::ParameterValue, 'Check that every maintained document''s local links and anchors resolve')
            [CompletionResult]::new('examples', 'examples', [CompletionResultType]::ParameterValue, 'Verify every documented example against its fixture contract')
            [CompletionResult]::new('pins', 'pins', [CompletionResultType]::ParameterValue, 'Check that every documented install pin matches the workspace version')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;docs;help;sync' {
            break
        }
        'do-harness;docs;help;init' {
            break
        }
        'do-harness;docs;help;links' {
            break
        }
        'do-harness;docs;help;examples' {
            break
        }
        'do-harness;docs;help;pins' {
            break
        }
        'do-harness;docs;help;help' {
            break
        }
        'do-harness;invariants' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Verify every decision header in `plans/invariants.json` — its required fields, its referenced scripts, and its invariant text')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;invariants;check' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;invariants;help' {
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Verify every decision header in `plans/invariants.json` — its required fields, its referenced scripts, and its invariant text')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;invariants;help;check' {
            break
        }
        'do-harness;invariants;help;help' {
            break
        }
        'do-harness;compliance' {
            [CompletionResult]::new('--framework', '--framework', [CompletionResultType]::ParameterName, 'Filter framework (owasp, nist, eu, soc; hyphenated ids accepted)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;audit-chain' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;dora' {
            [CompletionResult]::new('--days', '--days', [CompletionResultType]::ParameterName, 'Rolling window in days (overrides the pinned policy for this run)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--source', '--source', [CompletionResultType]::ParameterName, 'Where the numbers come from')
            [CompletionResult]::new('--now', '--now', [CompletionResultType]::ParameterName, 'Measurement clock as Unix seconds (default: system clock)')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--record', '--record', [CompletionResultType]::ParameterName, 'Persist the snapshot into the state database')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;ci-explain' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;ci' {
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;completions' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;man' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;feedback' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('draft', 'draft', [CompletionResultType]::ParameterValue, 'Generate a local feedback draft from recurring or severe failure evidence')
            [CompletionResult]::new('submit', 'submit', [CompletionResultType]::ParameterValue, 'Explicitly submit a feedback draft')
            [CompletionResult]::new('auto', 'auto', [CompletionResultType]::ParameterValue, 'Fully automated end-to-end feedback generation, deduplication, and submission')
            [CompletionResult]::new('report', 'report', [CompletionResultType]::ParameterValue, 'File a defect report against the tool''s own repository')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;feedback;draft' {
            [CompletionResult]::new('--repo', '--repo', [CompletionResultType]::ParameterName, 'Target repository (`OWNER/REPO`)')
            [CompletionResult]::new('--days', '--days', [CompletionResultType]::ParameterName, 'Historical search window in days (default: 30)')
            [CompletionResult]::new('--min-fires', '--min-fires', [CompletionResultType]::ParameterName, 'Minimum independent attributable fires required (default: 3)')
            [CompletionResult]::new('--out', '--out', [CompletionResultType]::ParameterName, 'Write draft to specific file path')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;feedback;submit' {
            [CompletionResult]::new('--draft', '--draft', [CompletionResultType]::ParameterName, 'Path to the prepared draft JSON file')
            [CompletionResult]::new('--repo', '--repo', [CompletionResultType]::ParameterName, 'Target repository override')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--yes', '--yes', [CompletionResultType]::ParameterName, 'Skip interactive confirmation (unattended mode)')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Perform search and preview without creating an issue')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;feedback;auto' {
            [CompletionResult]::new('--repo', '--repo', [CompletionResultType]::ParameterName, 'Target repository (`OWNER/REPO`)')
            [CompletionResult]::new('--days', '--days', [CompletionResultType]::ParameterName, 'Historical search window in days (default: 30)')
            [CompletionResult]::new('--min-fires', '--min-fires', [CompletionResultType]::ParameterName, 'Minimum independent attributable fires required (default: 3)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Perform candidate generation and deduplication search without publishing')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;feedback;report' {
            [CompletionResult]::new('--repo', '--repo', [CompletionResultType]::ParameterName, 'Target repository override (default: the tool''s own repository)')
            [CompletionResult]::new('--error', '--error', [CompletionResultType]::ParameterName, 'Failure message to report')
            [CompletionResult]::new('--log', '--log', [CompletionResultType]::ParameterName, 'Log file whose tail is attached to the report')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--warning', '--warning', [CompletionResultType]::ParameterName, 'Classify the report as a warning rather than an error')
            [CompletionResult]::new('--yes', '--yes', [CompletionResultType]::ParameterName, 'Skip interactive confirmation (unattended mode)')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Perform search and preview without creating an issue')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;feedback;help' {
            [CompletionResult]::new('draft', 'draft', [CompletionResultType]::ParameterValue, 'Generate a local feedback draft from recurring or severe failure evidence')
            [CompletionResult]::new('submit', 'submit', [CompletionResultType]::ParameterValue, 'Explicitly submit a feedback draft')
            [CompletionResult]::new('auto', 'auto', [CompletionResultType]::ParameterValue, 'Fully automated end-to-end feedback generation, deduplication, and submission')
            [CompletionResult]::new('report', 'report', [CompletionResultType]::ParameterValue, 'File a defect report against the tool''s own repository')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;feedback;help;draft' {
            break
        }
        'do-harness;feedback;help;submit' {
            break
        }
        'do-harness;feedback;help;auto' {
            break
        }
        'do-harness;feedback;help;report' {
            break
        }
        'do-harness;feedback;help;help' {
            break
        }
        'do-harness;job' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('run', 'run', [CompletionResultType]::ParameterValue, 'Run an explicitly authorized unattended job from a spec')
            [CompletionResult]::new('status', 'status', [CompletionResultType]::ParameterValue, 'Report durable job receipts without running anything')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;job;run' {
            [CompletionResult]::new('--spec', '--spec', [CompletionResultType]::ParameterName, 'Job spec (TOML) naming the task, revision, executor, and limits')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('--resume', '--resume', [CompletionResultType]::ParameterName, 'Continue an interrupted job with its remaining budget')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;job;status' {
            [CompletionResult]::new('--id', '--id', [CompletionResultType]::ParameterName, 'Job id (default: every recorded job)')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;job;help' {
            [CompletionResult]::new('run', 'run', [CompletionResultType]::ParameterValue, 'Run an explicitly authorized unattended job from a spec')
            [CompletionResult]::new('status', 'status', [CompletionResultType]::ParameterValue, 'Report durable job receipts without running anything')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;job;help;run' {
            break
        }
        'do-harness;job;help;status' {
            break
        }
        'do-harness;job;help;help' {
            break
        }
        'do-harness;design-review' {
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('run', 'run', [CompletionResultType]::ParameterValue, 'Assemble a frozen packet from a design document, launch one fresh reviewer process, and record the sanitized outcome')
            [CompletionResult]::new('dispose', 'dispose', [CompletionResultType]::ParameterValue, 'Disposition a recorded finding as confirmed, rejected, or unresolved')
            [CompletionResult]::new('bridge', 'bridge', [CompletionResultType]::ParameterValue, 'Act as a host file-handoff reviewer bridge: packet on stdin, findings on stdout. Exit 9 with `capability unavailable` on stderr when no findings file appears within the wait')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;design-review;run' {
            [CompletionResult]::new('--design-doc', '--design-doc', [CompletionResultType]::ParameterName, 'Frozen design document (repository-relative path)')
            [CompletionResult]::new('--revision', '--revision', [CompletionResultType]::ParameterName, 'Revision every packet path is pinned to')
            [CompletionResult]::new('--record-out', '--record-out', [CompletionResultType]::ParameterName, 'Write the sanitized record here (canonical JSON)')
            [CompletionResult]::new('--review-id', '--review-id', [CompletionResultType]::ParameterName, 'Opaque review identifier (default: record-out file stem)')
            [CompletionResult]::new('--packet-out', '--packet-out', [CompletionResultType]::ParameterName, 'Write the assembled packet here (canonical JSON)')
            [CompletionResult]::new('--objective', '--objective', [CompletionResultType]::ParameterName, 'The concrete design risk in one or two sentences')
            [CompletionResult]::new('--intended-behavior', '--intended-behavior', [CompletionResultType]::ParameterName, 'Expected observable behavior')
            [CompletionResult]::new('--constraint', '--constraint', [CompletionResultType]::ParameterName, 'Explicit constraint (repeatable)')
            [CompletionResult]::new('--proposed-contract', '--proposed-contract', [CompletionResultType]::ParameterName, 'The candidate contract (signatures, schemas, semantics)')
            [CompletionResult]::new('--open-question', '--open-question', [CompletionResultType]::ParameterName, 'Open question the author has genuinely not decided (repeatable)')
            [CompletionResult]::new('--source-path', '--source-path', [CompletionResultType]::ParameterName, 'Repository-relative source path (repeatable)')
            [CompletionResult]::new('--test-path', '--test-path', [CompletionResultType]::ParameterName, 'Repository-relative test path (repeatable)')
            [CompletionResult]::new('--doc-path', '--doc-path', [CompletionResultType]::ParameterName, 'Repository-relative document path (repeatable)')
            [CompletionResult]::new('--reviewer-command-json', '--reviewer-command-json', [CompletionResultType]::ParameterName, 'Reviewer process argv (JSON string array) that receives the packet on stdin. Explicit opt-in: without it nothing launches and the record says `not_run`')
            [CompletionResult]::new('--parent-marker', '--parent-marker', [CompletionResultType]::ParameterName, 'Parent-only isolation marker probed in the captured reviewer output; a leaked marker fails the review')
            [CompletionResult]::new('--limit-timeout', '--limit-timeout', [CompletionResultType]::ParameterName, 'Reviewer deadline in seconds (default 300)')
            [CompletionResult]::new('--limit-findings', '--limit-findings', [CompletionResultType]::ParameterName, 'Material-findings cap (default 5)')
            [CompletionResult]::new('--limit-output', '--limit-output', [CompletionResultType]::ParameterName, 'Reviewer output cap in bytes (default 65536)')
            [CompletionResult]::new('--meta', '--meta', [CompletionResultType]::ParameterName, 'Host/client/model provenance recorded with the record (JSON object)')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;design-review;dispose' {
            [CompletionResult]::new('--record', '--record', [CompletionResultType]::ParameterName, 'Record file to update')
            [CompletionResult]::new('--finding-id', '--finding-id', [CompletionResultType]::ParameterName, 'Finding id to disposition')
            [CompletionResult]::new('--status', '--status', [CompletionResultType]::ParameterName, 'Disposition verdict')
            [CompletionResult]::new('--note', '--note', [CompletionResultType]::ParameterName, 'Evidence-backed note recorded with the disposition')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;design-review;bridge' {
            [CompletionResult]::new('--handoff-dir', '--handoff-dir', [CompletionResultType]::ParameterName, 'Handoff directory for `packet.json` and `findings.json`')
            [CompletionResult]::new('--max-wait-s', '--max-wait-s', [CompletionResultType]::ParameterName, 'Seconds to wait for the findings file before reporting the capability unavailable')
            [CompletionResult]::new('--root', '--root', [CompletionResultType]::ParameterName, 'Workspace root override (default: walk up from cwd)')
            [CompletionResult]::new('--config', '--config', [CompletionResultType]::ParameterName, 'Explicit path to do-harness.toml')
            [CompletionResult]::new('--output', '--output', [CompletionResultType]::ParameterName, 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)')
            [CompletionResult]::new('-q', '-q', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress PASS/WARN verdict lines and the success footer')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Dry run without side effects')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
        'do-harness;design-review;help' {
            [CompletionResult]::new('run', 'run', [CompletionResultType]::ParameterValue, 'Assemble a frozen packet from a design document, launch one fresh reviewer process, and record the sanitized outcome')
            [CompletionResult]::new('dispose', 'dispose', [CompletionResultType]::ParameterValue, 'Disposition a recorded finding as confirmed, rejected, or unresolved')
            [CompletionResult]::new('bridge', 'bridge', [CompletionResultType]::ParameterValue, 'Act as a host file-handoff reviewer bridge: packet on stdin, findings on stdout. Exit 9 with `capability unavailable` on stderr when no findings file appears within the wait')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;design-review;help;run' {
            break
        }
        'do-harness;design-review;help;dispose' {
            break
        }
        'do-harness;design-review;help;bridge' {
            break
        }
        'do-harness;design-review;help;help' {
            break
        }
        'do-harness;help' {
            [CompletionResult]::new('version', 'version', [CompletionResultType]::ParameterValue, 'Print CLI version information')
            [CompletionResult]::new('verify', 'verify', [CompletionResultType]::ParameterValue, 'Run computational sensors')
            [CompletionResult]::new('migrate', 'migrate', [CompletionResultType]::ParameterValue, 'Migrate do-harness.toml to the current configuration schema')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List sensor names')
            [CompletionResult]::new('revalidate', 'revalidate', [CompletionResultType]::ParameterValue, 'Report which scenarios, sensors, and checks an observed change invalidates, without running anything')
            [CompletionResult]::new('explain', 'explain', [CompletionResultType]::ParameterValue, 'Explain which sensors the current change selects, without running them')
            [CompletionResult]::new('lint', 'lint', [CompletionResultType]::ParameterValue, 'Lint the feedforward guides (AGENTS.md and skills) against the sensors')
            [CompletionResult]::new('status', 'status', [CompletionResultType]::ParameterValue, 'Report verification evidence freshness without running sensors')
            [CompletionResult]::new('sync', 'sync', [CompletionResultType]::ParameterValue, 'Refresh `origin/main` and reconcile the local `main` branch')
            [CompletionResult]::new('pr', 'pr', [CompletionResultType]::ParameterValue, 'Deterministic PR analysis (read-only; works in any git repository)')
            [CompletionResult]::new('skills', 'skills', [CompletionResultType]::ParameterValue, 'Inspect and select skills by progressive disclosure')
            [CompletionResult]::new('init-db', 'init-db', [CompletionResultType]::ParameterValue, 'Apply pending database migrations')
            [CompletionResult]::new('seed', 'seed', [CompletionResultType]::ParameterValue, 'Seed invariants from plans/invariants.json')
            [CompletionResult]::new('init', 'init', [CompletionResultType]::ParameterValue, 'Scaffold a harness workspace in a target directory')
            [CompletionResult]::new('setup', 'setup', [CompletionResultType]::ParameterValue, 'Configure optional web pack dependencies and environment after `init`')
            [CompletionResult]::new('task', 'task', [CompletionResultType]::ParameterValue, 'Inspect and export task state')
            [CompletionResult]::new('trace', 'trace', [CompletionResultType]::ParameterValue, 'Record and list interaction traces')
            [CompletionResult]::new('distill', 'distill', [CompletionResultType]::ParameterValue, 'Extract a heuristic from a resolved trace into a skill. Review output against the anti-AI-slop checklist (.agents/skills/skill-creator/references/anti_ai_slop.md)')
            [CompletionResult]::new('errors', 'errors', [CompletionResultType]::ParameterValue, 'Inspect and clear fail-fast error signatures')
            [CompletionResult]::new('loc', 'loc', [CompletionResultType]::ParameterValue, 'Report line-of-code state for the 500-LOC invariant')
            [CompletionResult]::new('split', 'split', [CompletionResultType]::ParameterValue, 'Extract a large top-level item into a sibling module')
            [CompletionResult]::new('helpers', 'helpers', [CompletionResultType]::ParameterValue, 'Run the shipped helper sensors natively (commitlint/deps/audit/magic-numbers)')
            [CompletionResult]::new('eval', 'eval', [CompletionResultType]::ParameterValue, 'Validate skill structure and benchmark skill evals')
            [CompletionResult]::new('hook', 'hook', [CompletionResultType]::ParameterValue, 'Manage git hooks that run `do-harness verify`')
            [CompletionResult]::new('doctor', 'doctor', [CompletionResultType]::ParameterValue, 'Run diagnostic checks on binary resolution and git hook health')
            [CompletionResult]::new('metrics', 'metrics', [CompletionResultType]::ParameterValue, 'Report harness trends: sensor stats, strikes, eval pass-rate history')
            [CompletionResult]::new('report', 'report', [CompletionResultType]::ParameterValue, 'Export recorded sensor executions (durations, exit codes, failures)')
            [CompletionResult]::new('timeline', 'timeline', [CompletionResultType]::ParameterValue, 'Render an offline timeline of saved verification attempts (issue #647)')
            [CompletionResult]::new('sensor', 'sensor', [CompletionResultType]::ParameterValue, 'Scaffold and validate a new sensor entry')
            [CompletionResult]::new('learn', 'learn', [CompletionResultType]::ParameterValue, 'Draft skill/guide updates from sensors that keep firing (never applies them)')
            [CompletionResult]::new('overlap', 'overlap', [CompletionResultType]::ParameterValue, 'Rank skill pairs by guidance overlap (Tier-2 distinctiveness advisory)')
            [CompletionResult]::new('maintenance', 'maintenance', [CompletionResultType]::ParameterValue, 'Prune old beats and compact the state database')
            [CompletionResult]::new('cleanup', 'cleanup', [CompletionResultType]::ParameterValue, 'Reclaim build output, checkout worktrees, or orphaned checkouts')
            [CompletionResult]::new('release', 'release', [CompletionResultType]::ParameterValue, 'Release tooling: derive the next version, compose, validate, and seed the `GitHub` Release body, and record or reconcile the publication journal')
            [CompletionResult]::new('docs', 'docs', [CompletionResultType]::ParameterValue, 'Verify the CLI-generated documentation blocks; `--write` rewrites them')
            [CompletionResult]::new('invariants', 'invariants', [CompletionResultType]::ParameterValue, 'Guard the architecture decision record (`plans/invariants.json`)')
            [CompletionResult]::new('compliance', 'compliance', [CompletionResultType]::ParameterValue, 'Print compliance mapping to OWASP Agentic Top 10, NIST AI RMF, and EU AI Act')
            [CompletionResult]::new('audit-chain', 'audit-chain', [CompletionResultType]::ParameterValue, 'Recompute workflow event hash chain and report first divergence')
            [CompletionResult]::new('dora', 'dora', [CompletionResultType]::ParameterValue, 'Derive DORA deployment metrics from git history (deterministic, read-only)')
            [CompletionResult]::new('ci-explain', 'ci-explain', [CompletionResultType]::ParameterValue, 'Explain a CI run''s failures and cancellations with local repro commands')
            [CompletionResult]::new('completions', 'completions', [CompletionResultType]::ParameterValue, 'Generate shell completions')
            [CompletionResult]::new('man', 'man', [CompletionResultType]::ParameterValue, 'Generate man page documentation')
            [CompletionResult]::new('feedback', 'feedback', [CompletionResultType]::ParameterValue, 'Manage impact-gated feedback and issue proposals')
            [CompletionResult]::new('job', 'job', [CompletionResultType]::ParameterValue, 'Run and inspect explicitly invoked unattended jobs')
            [CompletionResult]::new('design-review', 'design-review', [CompletionResultType]::ParameterValue, 'Run an opt-in fresh-context design review (works in any git repository)')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'do-harness;help;version' {
            break
        }
        'do-harness;help;verify' {
            break
        }
        'do-harness;help;migrate' {
            break
        }
        'do-harness;help;list' {
            break
        }
        'do-harness;help;revalidate' {
            break
        }
        'do-harness;help;explain' {
            break
        }
        'do-harness;help;lint' {
            break
        }
        'do-harness;help;status' {
            break
        }
        'do-harness;help;sync' {
            break
        }
        'do-harness;help;pr' {
            [CompletionResult]::new('no-effect', 'no-effect', [CompletionResultType]::ParameterValue, 'Report the prospective merge impact of a PR or revision range')
            [CompletionResult]::new('review', 'review', [CompletionResultType]::ParameterValue, 'Emit the semantic residual: changed units evidence could not prove')
            [CompletionResult]::new('ready', 'ready', [CompletionResultType]::ParameterValue, 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations')
            [CompletionResult]::new('approve-runs', 'approve-runs', [CompletionResultType]::ParameterValue, 'Approve the held workflow runs of a release pull request; anything outside the release policy (branch, workflow, actor) is listed and left for human review')
            [CompletionResult]::new('checks', 'checks', [CompletionResultType]::ParameterValue, 'Classify a pull request''s CI checks and commit statuses; fail closed on unknown')
            [CompletionResult]::new('waivers', 'waivers', [CompletionResultType]::ParameterValue, 'Classify patch-coverage residue: waivable classes and lines needing tests')
            [CompletionResult]::new('disposition', 'disposition', [CompletionResultType]::ParameterValue, 'Record a structured disposition for a review, thread, comment, or finding')
            [CompletionResult]::new('findings', 'findings', [CompletionResultType]::ParameterValue, 'Collect and classify findings (annotations, code scanning, artifacts) and track issues')
            [CompletionResult]::new('sweep', 'sweep', [CompletionResultType]::ParameterValue, 'Orchestrate a deterministic, sequential PR sweep (read-only by default)')
            [CompletionResult]::new('explain', 'explain', [CompletionResultType]::ParameterValue, 'Explain one operation''s effective repository rule, read-only and without any `gh` call: `merge` currently resolves `author_policy` only')
            [CompletionResult]::new('update-base', 'update-base', [CompletionResultType]::ParameterValue, 'Update a pull request''s branch to the latest base without overwriting author work (default is read-only; `--execute` acts only on an authorized own/known-bot head)')
            break
        }
        'do-harness;help;pr;no-effect' {
            break
        }
        'do-harness;help;pr;review' {
            break
        }
        'do-harness;help;pr;ready' {
            break
        }
        'do-harness;help;pr;approve-runs' {
            break
        }
        'do-harness;help;pr;checks' {
            break
        }
        'do-harness;help;pr;waivers' {
            break
        }
        'do-harness;help;pr;disposition' {
            break
        }
        'do-harness;help;pr;findings' {
            break
        }
        'do-harness;help;pr;sweep' {
            break
        }
        'do-harness;help;pr;explain' {
            break
        }
        'do-harness;help;pr;update-base' {
            break
        }
        'do-harness;help;skills' {
            [CompletionResult]::new('suggest', 'suggest', [CompletionResultType]::ParameterValue, 'Rank skills by relevance to a query using metadata only')
            [CompletionResult]::new('drift', 'drift', [CompletionResultType]::ParameterValue, 'Check manifest-managed shared skills against their pinned digests')
            [CompletionResult]::new('docs', 'docs', [CompletionResultType]::ParameterValue, 'Check that `docs/skills.md` documents exactly the skills in the tree and that relative links in skill entry points resolve; `--fix` rebuilds the catalog table')
            [CompletionResult]::new('refresh-validator', 'refresh-validator', [CompletionResultType]::ParameterValue, 'Replace only the installed skill-creator structure validator')
            break
        }
        'do-harness;help;skills;suggest' {
            break
        }
        'do-harness;help;skills;drift' {
            break
        }
        'do-harness;help;skills;docs' {
            break
        }
        'do-harness;help;skills;refresh-validator' {
            break
        }
        'do-harness;help;init-db' {
            break
        }
        'do-harness;help;seed' {
            break
        }
        'do-harness;help;init' {
            break
        }
        'do-harness;help;setup' {
            [CompletionResult]::new('web', 'web', [CompletionResultType]::ParameterValue, 'Bootstrap the web audit pack: check the playwright/@axe-core/playwright/ lighthouse peer dependencies, install what is missing, and patch `do-harness.toml` with the `WEB_AUDIT_*` environment block')
            break
        }
        'do-harness;help;setup;web' {
            break
        }
        'do-harness;help;task' {
            [CompletionResult]::new('ready', 'ready', [CompletionResultType]::ParameterValue, 'Print the deterministic readiness projection (read-only, #753)')
            [CompletionResult]::new('claim', 'claim', [CompletionResultType]::ParameterValue, 'Atomically claim a task for one worker (cooperative, opt-in)')
            [CompletionResult]::new('release', 'release', [CompletionResultType]::ParameterValue, 'Release the caller''s own claim with its fencing token')
            [CompletionResult]::new('recover', 'recover', [CompletionResultType]::ParameterValue, 'Explicitly recover an abandoned claim; the old token becomes stale')
            [CompletionResult]::new('claims', 'claims', [CompletionResultType]::ParameterValue, 'List claims, active first, in stable task order')
            [CompletionResult]::new('dep', 'dep', [CompletionResultType]::ParameterValue, 'Manage dependency edges between tasks')
            [CompletionResult]::new('barrier', 'barrier', [CompletionResultType]::ParameterValue, 'Record an integration barrier receipt after combined predecessor work was verified in the integration checkout')
            [CompletionResult]::new('export', 'export', [CompletionResultType]::ParameterValue, 'Write the task list to plans/tasks.json or specified output')
            [CompletionResult]::new('import', 'import', [CompletionResultType]::ParameterValue, 'Validate plans/tasks.json against the state database')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'Print tasks from the state database')
            [CompletionResult]::new('show', 'show', [CompletionResultType]::ParameterValue, 'Show details for a specific task')
            [CompletionResult]::new('context', 'context', [CompletionResultType]::ParameterValue, 'Assemble a bounded, read-only resume context for a task')
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Add a task in `pending` state')
            [CompletionResult]::new('advance', 'advance', [CompletionResultType]::ParameterValue, 'Advance the task''s subtask pointer')
            [CompletionResult]::new('done', 'done', [CompletionResultType]::ParameterValue, 'Mark a task done once its sensor-gated subtasks have passed')
            [CompletionResult]::new('fail', 'fail', [CompletionResultType]::ParameterValue, 'Mark a task failed')
            [CompletionResult]::new('remove', 'remove', [CompletionResultType]::ParameterValue, 'Remove or cancel a task')
            break
        }
        'do-harness;help;task;ready' {
            break
        }
        'do-harness;help;task;claim' {
            break
        }
        'do-harness;help;task;release' {
            break
        }
        'do-harness;help;task;recover' {
            break
        }
        'do-harness;help;task;claims' {
            break
        }
        'do-harness;help;task;dep' {
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Declare that a task must not start before another task is done')
            [CompletionResult]::new('remove', 'remove', [CompletionResultType]::ParameterValue, 'Remove a dependency edge')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List every dependency edge in stable order')
            break
        }
        'do-harness;help;task;dep;add' {
            break
        }
        'do-harness;help;task;dep;remove' {
            break
        }
        'do-harness;help;task;dep;list' {
            break
        }
        'do-harness;help;task;barrier' {
            break
        }
        'do-harness;help;task;export' {
            break
        }
        'do-harness;help;task;import' {
            break
        }
        'do-harness;help;task;list' {
            break
        }
        'do-harness;help;task;show' {
            break
        }
        'do-harness;help;task;context' {
            break
        }
        'do-harness;help;task;add' {
            break
        }
        'do-harness;help;task;advance' {
            break
        }
        'do-harness;help;task;done' {
            break
        }
        'do-harness;help;task;fail' {
            break
        }
        'do-harness;help;task;remove' {
            break
        }
        'do-harness;help;trace' {
            [CompletionResult]::new('add', 'add', [CompletionResultType]::ParameterValue, 'Record a trace of an executed command and its resolution')
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'Print traces for a session')
            [CompletionResult]::new('find', 'find', [CompletionResultType]::ParameterValue, 'Find recorded traces by a literal fragment of a command, error, or resolution')
            [CompletionResult]::new('sessions', 'sessions', [CompletionResultType]::ParameterValue, 'List distinct trace session identifiers')
            break
        }
        'do-harness;help;trace;add' {
            break
        }
        'do-harness;help;trace;list' {
            break
        }
        'do-harness;help;trace;find' {
            break
        }
        'do-harness;help;trace;sessions' {
            break
        }
        'do-harness;help;distill' {
            break
        }
        'do-harness;help;errors' {
            [CompletionResult]::new('list', 'list', [CompletionResultType]::ParameterValue, 'List fail-fast error signatures (prefixed with `sensor:`)')
            [CompletionResult]::new('clear', 'clear', [CompletionResultType]::ParameterValue, 'Clear fail-fast error signatures (`--sensor sensor:<name>`)')
            break
        }
        'do-harness;help;errors;list' {
            break
        }
        'do-harness;help;errors;clear' {
            break
        }
        'do-harness;help;loc' {
            break
        }
        'do-harness;help;split' {
            break
        }
        'do-harness;help;helpers' {
            [CompletionResult]::new('commitlint', 'commitlint', [CompletionResultType]::ParameterValue, 'Enforce conventional commits with lowercase subjects (commitlint sensor)')
            [CompletionResult]::new('deps', 'deps', [CompletionResultType]::ParameterValue, 'Dependency-direction and cargo-deny gate (deps sensor)')
            [CompletionResult]::new('ci-workflow-costs', 'ci-workflow-costs', [CompletionResultType]::ParameterValue, 'Machine-readable CI workflow cost report and baseline validity check (ci-workflow-costs sensor)')
            [CompletionResult]::new('audit', 'audit', [CompletionResultType]::ParameterValue, '`RustSec` advisory scan via cargo-audit (audit sensor)')
            [CompletionResult]::new('privacy', 'privacy', [CompletionResultType]::ParameterValue, 'Non-placeholder email addresses in the shipped templates, skills, or `AGENTS.md` (privacy sensor)')
            [CompletionResult]::new('promotions', 'promotions', [CompletionResultType]::ParameterValue, 'Coherence gate for recorded `*-promotion` decisions against the shipped guardian-proxy default features (check-promotions sensor)')
            [CompletionResult]::new('untrusted-ingest', 'untrusted-ingest', [CompletionResultType]::ParameterValue, 'Prove the attacker-controlled ingest skills hold no dynamic-execution sink (untrusted-ingest sensor)')
            [CompletionResult]::new('repo-links', 'repo-links', [CompletionResultType]::ParameterValue, 'No shipped surface may name this repository where the current one is meant (repo-links sensor)')
            [CompletionResult]::new('magic-numbers', 'magic-numbers', [CompletionResultType]::ParameterValue, 'Numeric literals that carry meaning must be named constants (magic-numbers sensor)')
            break
        }
        'do-harness;help;helpers;commitlint' {
            break
        }
        'do-harness;help;helpers;deps' {
            break
        }
        'do-harness;help;helpers;ci-workflow-costs' {
            break
        }
        'do-harness;help;helpers;audit' {
            break
        }
        'do-harness;help;helpers;privacy' {
            break
        }
        'do-harness;help;helpers;promotions' {
            break
        }
        'do-harness;help;helpers;untrusted-ingest' {
            break
        }
        'do-harness;help;helpers;repo-links' {
            break
        }
        'do-harness;help;helpers;magic-numbers' {
            break
        }
        'do-harness;help;eval' {
            break
        }
        'do-harness;help;hook' {
            [CompletionResult]::new('install', 'install', [CompletionResultType]::ParameterValue, 'Write pre-commit and pre-push hooks into `.git/hooks/`')
            [CompletionResult]::new('uninstall', 'uninstall', [CompletionResultType]::ParameterValue, 'Remove managed hooks, leaving foreign hook files untouched')
            [CompletionResult]::new('status', 'status', [CompletionResultType]::ParameterValue, 'Show whether the managed hooks and release binary are present')
            [CompletionResult]::new('diff', 'diff', [CompletionResultType]::ParameterValue, 'Show diff between installed hooks and current templates')
            [CompletionResult]::new('guard', 'guard', [CompletionResultType]::ParameterValue, 'Refuse a commit on a protected branch (run by the pre-commit hook)')
            break
        }
        'do-harness;help;hook;install' {
            break
        }
        'do-harness;help;hook;uninstall' {
            break
        }
        'do-harness;help;hook;status' {
            break
        }
        'do-harness;help;hook;diff' {
            break
        }
        'do-harness;help;hook;guard' {
            break
        }
        'do-harness;help;doctor' {
            [CompletionResult]::new('pr-policy', 'pr-policy', [CompletionResultType]::ParameterValue, 'Check repository PR merge policy against configured expectations')
            break
        }
        'do-harness;help;doctor;pr-policy' {
            break
        }
        'do-harness;help;metrics' {
            [CompletionResult]::new('pr', 'pr', [CompletionResultType]::ParameterValue, 'PR-loop measures: time-to-green, pushes per green, waivers, comments, cancelled runs, reruns')
            [CompletionResult]::new('tokens', 'tokens', [CompletionResultType]::ParameterValue, 'Agent token usage: read one agent CLI''s session counters read-only, print the report, and record a metrics event')
            break
        }
        'do-harness;help;metrics;pr' {
            break
        }
        'do-harness;help;metrics;tokens' {
            break
        }
        'do-harness;help;report' {
            break
        }
        'do-harness;help;timeline' {
            break
        }
        'do-harness;help;sensor' {
            [CompletionResult]::new('new', 'new', [CompletionResultType]::ParameterValue, 'Add a validated `[[sensors]]` entry to do-harness.toml')
            break
        }
        'do-harness;help;sensor;new' {
            break
        }
        'do-harness;help;learn' {
            break
        }
        'do-harness;help;overlap' {
            break
        }
        'do-harness;help;maintenance' {
            break
        }
        'do-harness;help;cleanup' {
            break
        }
        'do-harness;help;release' {
            [CompletionResult]::new('status', 'status', [CompletionResultType]::ParameterValue, 'Report the version, the newest reachable release tag, the commits since it, and the bump the policy table derives')
            [CompletionResult]::new('next', 'next', [CompletionResultType]::ParameterValue, 'The same derivation as `status`, as `--format text` (the default) or `--format json` for a caller that parses instead of reads')
            [CompletionResult]::new('eligible', 'eligible', [CompletionResultType]::ParameterValue, 'Report whether a derived bump clears the batch threshold: the gate the release workflow consumes before it opens a proposal')
            [CompletionResult]::new('prepare', 'prepare', [CompletionResultType]::ParameterValue, 'Apply a version to every file the `[release]` table declares: the workspace version, dependency pins, package manifests, install pins, and the declared lockfile and generated-artifact steps')
            [CompletionResult]::new('self-test', 'self-test', [CompletionResultType]::ParameterValue, 'Hermetic can-fail proofs for the derivation, the batch gate, the version guard, and the sweep: run it in any repository to prove the policy this binary ships still answers that history. Nothing touches the network or the checkout')
            [CompletionResult]::new('notes', 'notes', [CompletionResultType]::ParameterValue, 'Compose, validate, and seed the `GitHub` Release body')
            [CompletionResult]::new('journal', 'journal', [CompletionResultType]::ParameterValue, 'Record and validate the publication journal: one bounded record per stage, scoped to the repository, tag, release commit, run, and attempt')
            [CompletionResult]::new('recovery', 'recovery', [CompletionResultType]::ParameterValue, 'Reconcile a journal against the remote state a caller observed, read-only. It names the first unverified stage and never authorizes a publication')
            [CompletionResult]::new('scaffold', 'scaffold', [CompletionResultType]::ParameterValue, 'Generate this repository''s release workflow from its own characteristics: the version source, the build targets, and the publish destinations')
            break
        }
        'do-harness;help;release;status' {
            break
        }
        'do-harness;help;release;next' {
            break
        }
        'do-harness;help;release;eligible' {
            break
        }
        'do-harness;help;release;prepare' {
            break
        }
        'do-harness;help;release;self-test' {
            break
        }
        'do-harness;help;release;notes' {
            [CompletionResult]::new('compose', 'compose', [CompletionResultType]::ParameterValue, 'Compose the release body: a curated header, the Consumer Impact Matrix, the artifact-version table, and the conventional-commit regrouped changelog. Hermetic: every input is a file')
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Fail unless the release body carries the sections a reader needs')
            [CompletionResult]::new('seed', 'seed', [CompletionResultType]::ParameterValue, 'Write the curated-header stub for one release, byte-identical to the template: the repository''s `.github/release-notes-template.md` when it exists, otherwise the copy embedded in the binary. An existing file is never overwritten')
            [CompletionResult]::new('self-test', 'self-test', [CompletionResultType]::ParameterValue, 'Hermetic can-fail proofs: composition, regrouping, and every refusal')
            break
        }
        'do-harness;help;release;notes;compose' {
            break
        }
        'do-harness;help;release;notes;check' {
            break
        }
        'do-harness;help;release;notes;seed' {
            break
        }
        'do-harness;help;release;notes;self-test' {
            break
        }
        'do-harness;help;release;journal' {
            [CompletionResult]::new('record', 'record', [CompletionResultType]::ParameterValue, 'Record one stage, creating the journal when the file does not exist yet. A later record for the same stage replaces the earlier one and never downgrades a verified stage; a failure reason is redacted before it is written')
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Validate a journal against the contract and print its summary')
            break
        }
        'do-harness;help;release;journal;record' {
            break
        }
        'do-harness;help;release;journal;check' {
            break
        }
        'do-harness;help;release;recovery' {
            break
        }
        'do-harness;help;release;scaffold' {
            break
        }
        'do-harness;help;docs' {
            [CompletionResult]::new('sync', 'sync', [CompletionResultType]::ParameterValue, 'Compare the generated documentation blocks with the CLI definitions; `--write` rewrites the fixable ones in place')
            [CompletionResult]::new('init', 'init', [CompletionResultType]::ParameterValue, 'Create the documentation contract an adopting repository does not have: `docs/cli.md` with a marker pair per generated block, the README `cli-commands` region, the rendered `tests/fixtures/cli-contract.json`, and a starter `docs/contracts.toml`. Existing files are never rewritten')
            [CompletionResult]::new('links', 'links', [CompletionResultType]::ParameterValue, 'Check that every maintained document''s local links and anchors resolve')
            [CompletionResult]::new('examples', 'examples', [CompletionResultType]::ParameterValue, 'Verify every documented example against its fixture contract')
            [CompletionResult]::new('pins', 'pins', [CompletionResultType]::ParameterValue, 'Check that every documented install pin matches the workspace version')
            break
        }
        'do-harness;help;docs;sync' {
            break
        }
        'do-harness;help;docs;init' {
            break
        }
        'do-harness;help;docs;links' {
            break
        }
        'do-harness;help;docs;examples' {
            break
        }
        'do-harness;help;docs;pins' {
            break
        }
        'do-harness;help;invariants' {
            [CompletionResult]::new('check', 'check', [CompletionResultType]::ParameterValue, 'Verify every decision header in `plans/invariants.json` — its required fields, its referenced scripts, and its invariant text')
            break
        }
        'do-harness;help;invariants;check' {
            break
        }
        'do-harness;help;compliance' {
            break
        }
        'do-harness;help;audit-chain' {
            break
        }
        'do-harness;help;dora' {
            break
        }
        'do-harness;help;ci-explain' {
            break
        }
        'do-harness;help;completions' {
            break
        }
        'do-harness;help;man' {
            break
        }
        'do-harness;help;feedback' {
            [CompletionResult]::new('draft', 'draft', [CompletionResultType]::ParameterValue, 'Generate a local feedback draft from recurring or severe failure evidence')
            [CompletionResult]::new('submit', 'submit', [CompletionResultType]::ParameterValue, 'Explicitly submit a feedback draft')
            [CompletionResult]::new('auto', 'auto', [CompletionResultType]::ParameterValue, 'Fully automated end-to-end feedback generation, deduplication, and submission')
            [CompletionResult]::new('report', 'report', [CompletionResultType]::ParameterValue, 'File a defect report against the tool''s own repository')
            break
        }
        'do-harness;help;feedback;draft' {
            break
        }
        'do-harness;help;feedback;submit' {
            break
        }
        'do-harness;help;feedback;auto' {
            break
        }
        'do-harness;help;feedback;report' {
            break
        }
        'do-harness;help;job' {
            [CompletionResult]::new('run', 'run', [CompletionResultType]::ParameterValue, 'Run an explicitly authorized unattended job from a spec')
            [CompletionResult]::new('status', 'status', [CompletionResultType]::ParameterValue, 'Report durable job receipts without running anything')
            break
        }
        'do-harness;help;job;run' {
            break
        }
        'do-harness;help;job;status' {
            break
        }
        'do-harness;help;design-review' {
            [CompletionResult]::new('run', 'run', [CompletionResultType]::ParameterValue, 'Assemble a frozen packet from a design document, launch one fresh reviewer process, and record the sanitized outcome')
            [CompletionResult]::new('dispose', 'dispose', [CompletionResultType]::ParameterValue, 'Disposition a recorded finding as confirmed, rejected, or unresolved')
            [CompletionResult]::new('bridge', 'bridge', [CompletionResultType]::ParameterValue, 'Act as a host file-handoff reviewer bridge: packet on stdin, findings on stdout. Exit 9 with `capability unavailable` on stderr when no findings file appears within the wait')
            break
        }
        'do-harness;help;design-review;run' {
            break
        }
        'do-harness;help;design-review;dispose' {
            break
        }
        'do-harness;help;design-review;bridge' {
            break
        }
        'do-harness;help;help' {
            break
        }
    })

    $completions.Where{ $_.CompletionText -like "$wordToComplete*" } |
        Sort-Object -Property ListItemText
}
