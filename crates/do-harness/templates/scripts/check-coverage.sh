#!/usr/bin/env bash
# check-coverage.sh — behavior inventory plus line/branch coverage thresholds.
#
# Sensor: scripts/check-coverage.sh
# Severity: warn
# Target threshold: 70% line coverage (codecov-style project target).
# Output: prints the behavior inventory, generates lcov.info, and reports
# `FINDINGS: <deficit>` — the line-percentage deficit against TARGET_PCT — for
# the blessed ratchet. The branch percentage is printed when the report carries
# one and never affects the ratchet number.
# Exit contract: non-zero when line coverage is below TARGET_PCT, when the
# measured surface is empty, or when the executed-test count cannot be read or
# falls below MIN_TESTS. The warn severity keeps local runs advisory while
# `verify --strict` (the release preflight) promotes the failure to a hard one,
# so the 70% line threshold actually gates a tag.
# Enforcement policy (fail-open on a missing tool, fail-closed when required),
# mirroring the other tool-dependent sensors: python3, cargo-llvm-cov, or
# cargo-nextest missing AND (CI=true OR DO_HARNESS_REQUIRE_TOOLS=1) -> FAIL,
# otherwise SKIP with the marker the runner surfaces.
#
# Methodology:
# - inventory (fast path): unique compiled behavior as unique(file, fn) per layer —
#   crates/*/src (owners), crates/*/tests (crate integration), src/ (root facade),
#   tests/ (root integration). No test execution, python3 only.
# - llvm-cov (proof path): workspace line percentage over the targets that
#   actually run, derived from the lcov report's LH/LF totals — never from a
#   stdout summary (`--lcov` prints none). Branch records (BRH/BRF) are treated
#   as opportunistic input: the sensor passes no `--branch` (the flag is
#   unstable and nightly-only), so on the pinned stable channel the report
#   carries none and the line-only verdict is the expected output; when a report
#   does carry them, the branch percentage is printed beside the line one and
#   never changes the ratchet number.
# - Test-LOC counts replace neither layer.
#
# Measurement surface: test-only and vendored sources execute themselves (a test
# file that runs is ~100% "covered") or are not the adopter's code, so counting
# them inflates the percentage without describing shipped behavior. The default
# IGNORE_RE drops `tests/`/`test/`, `fixtures/`, `vendor/`, `target/`,
# `node_modules/`, `*_tests.rs`/`*_tests/` modules, and the cargo registry.
# `--ignore-filename-regex` (or DO_HARNESS_COVERAGE_IGNORE) replaces it, and the
# verdict reports how many files were excluded so the surface is auditable from
# the log alone. Zero measured lines is a failure, not a percentage: there is
# nothing to judge.
#
# Executed-test guard: `cargo llvm-cov nextest` exiting 0 proves only that the
# command succeeded. The executed-test count is read from the run's own
# `N tests run` summary and compared against `--min-tests` (or
# DO_HARNESS_COVERAGE_MIN_TESTS, default 1); an unreadable count fails closed
# with the remedy, and a count below the minimum fails closed too, so a run that
# compiles the targets and executes nothing can never read as a verdict.
# The summary is read with its SGR styling removed: nextest bolds the counts and
# colour is enabled whenever the host looks like a colour terminal
# (`GITHUB_ACTIONS` does), so CI captures `\033[1m2490\033[0m tests run` where a
# local run captures `2490 tests run`. Parsing the raw text would read as an
# unreadable count on every CI run and as a pass locally — the guard would never
# be satisfiable where it gates a release.
#
# The ignore regex reaches awk as data (`ENVIRON`), never as a `-v` assignment:
# awk escape-processes a `-v` value, which turns a `\.` into a wildcard and
# prints an `awk: warning` beside the verdict. `--self-test` proves both the
# decorated-count and the literal-dot rules.
#
# Usage:
#   check-coverage.sh [inventory|llvm-cov] [dir] [--ignore-filename-regex RE]
#                     [--min-tests N]
#   check-coverage.sh measure <lcov.info> <run-output> [same flags]
#   check-coverage.sh --self-test
# The script measures the workspace that contains it unless `dir` is given.

set -euo pipefail

require_tools() { [[ "${CI:-}" == "true" || "${DO_HARNESS_REQUIRE_TOOLS:-}" == "1" ]]; }

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
SELF="$SCRIPT_DIR/$(basename "${BASH_SOURCE[0]}")"

DEFAULT_IGNORE_RE='(^|/)(tests?|fixtures|vendor|target|node_modules)(/|$)|(^|/)[^/]*_tests(/|\.rs$)|(^|/)\.cargo/registry(/|$)'
IGNORE_RE="${DO_HARNESS_COVERAGE_IGNORE:-$DEFAULT_IGNORE_RE}"
MIN_TESTS="${DO_HARNESS_COVERAGE_MIN_TESTS:-1}"
TARGET_PCT=70

MODE="all"
TARGET_DIR="$REPO_DIR"
MEASURE_ARGS=()

usage() {
    cat <<'EOF'
usage: check-coverage.sh [inventory|llvm-cov] [dir] [options]
       check-coverage.sh measure <lcov.info> <run-output> [options]
       check-coverage.sh --self-test

  inventory   behavior inventory only; executes no tests
  llvm-cov    inventory plus the cargo llvm-cov nextest proof
  measure     judge an existing report and captured run output
  --self-test hermetic can-fail proof of every rule in this script

options:
  --ignore-filename-regex RE  test-only/vendored paths to exclude
                              (default: tests, fixtures, vendor, target,
                              node_modules, *_tests, cargo registry)
  --min-tests N               minimum executed tests (default 1)
EOF
}

while (( $# > 0 )); do
    case "$1" in
        inventory|llvm-cov)
            [[ "$MODE" == "all" ]] || { echo "check-coverage.sh: mode already set to $MODE" >&2; exit 2; }
            MODE="$1"
            shift
            ;;
        measure)
            [[ "$MODE" == "all" ]] || { echo "check-coverage.sh: mode already set to $MODE" >&2; exit 2; }
            MODE="measure"
            shift
            ;;
        --self-test)
            [[ "$MODE" == "all" ]] || { echo "check-coverage.sh: mode already set to $MODE" >&2; exit 2; }
            MODE="self-test"
            shift
            ;;
        --ignore-filename-regex)
            if [[ $# -lt 2 || -z "$2" ]]; then
                echo "check-coverage.sh: --ignore-filename-regex needs a non-empty regular expression" >&2
                exit 2
            fi
            IGNORE_RE="$2"
            shift 2
            ;;
        --min-tests)
            if [[ $# -lt 2 || ! "$2" =~ ^[0-9]+$ ]]; then
                echo "check-coverage.sh: --min-tests needs a non-negative integer" >&2
                exit 2
            fi
            MIN_TESTS="$2"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        -*)
            echo "check-coverage.sh: unknown argument: $1 (see --help)" >&2
            exit 2
            ;;
        *)
            if [[ "$MODE" == "measure" ]]; then
                MEASURE_ARGS+=("$1")
            else
                TARGET_DIR="$1"
            fi
            shift
            ;;
    esac
done

[[ -n "$IGNORE_RE" ]] || IGNORE_RE="$DEFAULT_IGNORE_RE"

# Behavior map: unique test function declarations per canonical layer, sorted
# deterministically. No test execution and no toolchain beyond python3.
print_inventory() {
    if ! command -v python3 >/dev/null 2>&1; then
        if require_tools; then
            echo "FAIL: python3 is required when CI=true or DO_HARNESS_REQUIRE_TOOLS=1."
            exit 1
        fi
        echo "SKIP: python3 not installed; behavior inventory unavailable (install python3)."
        return 0
    fi
    python3 - <<'PY'
import os
import re

LAYER_LABEL = {
    "crates/*/src": "crates/*/src",
    "crates/*/tests": "crates/*/tests",
    "src/": "src/",
    "tests/": "tests/",
}
SKIP_DIRS = {"target", ".git", ".do-harness", ".agents", "node_modules"}
ATTR_RE = re.compile(r"#\s*\[\s*(?:[\w:]+::)?\w*test\b")
FN_RE = re.compile(r"\bfn\s+([a-zA-Z0-9_]+)")


def classify(relative):
    parts = relative.split("/")
    if len(parts) >= 3 and parts[0] == "crates":
        if parts[2] == "src":
            return "crates/*/src"
        if parts[2] == "tests" and "fixtures" not in parts:
            return "crates/*/tests"
    elif len(parts) >= 2 and parts[0] == "src":
        return "src/"
    elif len(parts) >= 2 and parts[0] == "tests" and "fixtures" not in parts:
        return "tests/"
    return None


def test_function(lines, index):
    """First `fn` name at most 15 lines below a test attribute, or None."""
    for following in lines[index + 1 : index + 15]:
        match = FN_RE.search(following)
        if match:
            return match.group(1)
        stripped = following.strip()
        if stripped and not stripped.startswith(("#[", "//", "/*", "*")):
            return None
    return None


counts = {layer: {"files": 0, "tests": 0, "unique": set()} for layer in LAYER_LABEL}

for root, dirs, files in os.walk("."):
    dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
    for name in sorted(files):
        if not name.endswith(".rs"):
            continue
        relative = os.path.relpath(os.path.join(root, name)).replace("\\", "/")
        layer = classify(relative)
        if layer is None:
            continue
        counts[layer]["files"] += 1
        try:
            with open(relative, encoding="utf-8", errors="ignore") as source:
                lines = source.readlines()
        except OSError:
            continue
        for index, line in enumerate(lines):
            if not ATTR_RE.search(line):
                continue
            counts[layer]["tests"] += 1
            name = test_function(lines, index)
            if name:
                counts[layer]["unique"].add((relative, name))

print("layer          | files | tests | unique(file, fn)")
print("---------------+-------+-------+------------------")
for layer in sorted(counts):
    entry = counts[layer]
    print(f"{layer:<14} | {entry['files']:>5} | {entry['tests']:>5} | {len(entry['unique']):>16}")
PY
}

# SGR escape sequence: CSI, the numeric parameters, and the final byte.
# `$'…'` builds the ESC byte, so the pattern carries no escape that sed has to
# reinterpret, and the `-E` dialect is identical on GNU and BSD sed.
SGR_SEQUENCE=$'\033\\[[0-9;]*[A-Za-z]'

# strip_sgr <file>
#
# Prints the file's text with ANSI styling removed. nextest decorates the
# counts it reports — `\033[1m2490\033[0m tests run` — and colour is enabled
# whenever the host advertises a colour terminal, which a GitHub Actions step
# does even though its stdout is a pipe. Removing the styling before the count
# is parsed keeps the executed-test guard independent of a tool's colour policy.
strip_sgr() {
    sed -E "s/${SGR_SEQUENCE}//g" "$1"
}

# judge_report <lcov.info> <captured run output>
#
# Filters the report's file records through IGNORE_RE, aggregates the kept
# LH/LF/BRH/BRF totals, reads the executed-test count from the run output, and
# prints the verdict. Returns 0 only when a percentage was measured, the
# executed-test count is readable and at least MIN_TESTS, and that percentage
# reaches TARGET_PCT — every other outcome fails closed with FINDINGS: 1 or the
# line deficit, so `verify --strict` can promote it.
judge_report() {
    local lcov="$1" run_output="$2" measured
    local line_pct branch_pct files excluded records tests_run

    if [[ ! -f "$lcov" ]]; then
        echo "FAIL: no lcov report at ${lcov}; cargo llvm-cov --lcov --output-path lcov.info writes it."
        echo "FINDINGS: 1"
        return 1
    fi
    if [[ ! -f "$run_output" ]]; then
        echo "FAIL: no captured cargo llvm-cov output at ${run_output}; the executed-test count cannot be read. Re-run the sensor so the run output is captured."
        echo "FINDINGS: 1"
        return 1
    fi

    if ! measured="$(
        IGNORE_RE="$IGNORE_RE" awk '
            # The regex arrives through the environment, not through `-v`: a
            # `-v` assignment is escape-processed, so `\.` became a wildcard
            # and awk printed an escape warning beside the verdict. Data read
            # from ENVIRON reaches the regex engine literally.
            BEGIN { keep = 1; ignore = ENVIRON["IGNORE_RE"] }
            /^SF:/ {
                path = substr($0, 4)
                keep = (path !~ ignore)
                if (keep) files++
                else excluded++
                records++
            }
            /^end_of_record/ { keep = 1 }
            /^(LF|LH|BRF|BRH):/ {
                if (keep) {
                    split($0, pair, ":")
                    if (pair[1] == "LF") lines_found += pair[2]
                    else if (pair[1] == "LH") lines_hit += pair[2]
                    else if (pair[1] == "BRF") branches_found += pair[2]
                    else branches_hit += pair[2]
                }
            }
            END {
                if (lines_found > 0) line_pct = sprintf("%.2f", 100 * lines_hit / lines_found)
                else line_pct = "-"
                if (branches_found > 0) branch_pct = sprintf("%.2f", 100 * branches_hit / branches_found)
                else branch_pct = "-"
                printf "%s %s %d %d %d\n", line_pct, branch_pct, files, excluded, records
            }
        ' "$lcov"
    )"; then
        echo "FAIL: could not parse ${lcov}; the ignore regex '${IGNORE_RE}' must be an awk extended regular expression."
        echo "FINDINGS: 1"
        return 1
    fi

    if [[ -z "$measured" ]]; then
        echo "FAIL: ${lcov} produced no measurement; the ignore regex '${IGNORE_RE}' may be unusable."
        echo "FINDINGS: 1"
        return 1
    fi

    read -r line_pct branch_pct files excluded records <<< "$measured"

    if [[ "$line_pct" == "-" ]]; then
        echo "FAIL: the report measured zero lines (${files} file(s) kept, ${excluded} of ${records} excluded); a report with no measured surface has no percentage to judge. Check --ignore-filename-regex and that the instrumented run produced line records."
        echo "FINDINGS: 1"
        return 1
    fi

    # Only the final nextest Summary can establish the count. Test output
    # quoting "N tests run" must never override a missing or zero count.
    if ! tests_run="$(strip_sgr "$run_output" | LC_ALL=C awk '
        /^[[:space:]]*Summary[[:space:]]+\[/ {
            count = ""
            if (!sub(/^[[:space:]]*Summary[[:space:]]+\[[^]]+\][[:space:]]+/, "")) next
            if ($1 ~ /^[0-9]+$/ && $2 ~ /^tests?$/ && $3 == "run:") count = $1
        }
        END { print count }
    ')"; then
        tests_run=""
    fi
    if [[ ! "$tests_run" =~ ^[0-9]+$ ]]; then
        echo "FAIL: could not read the executed-test count from the cargo llvm-cov output (no 'N tests run' summary, with or without ANSI styling). Re-run with cargo-nextest installed (cargo install cargo-nextest --locked) so the run reports what it executed."
        echo "FINDINGS: 1"
        return 1
    fi
    if (( tests_run < MIN_TESTS )); then
        echo "FAIL: ${tests_run} test(s) executed, below the required minimum of ${MIN_TESTS}; a run that executes too few tests does not measure the suite. Restore the suite, or lower --min-tests / DO_HARNESS_COVERAGE_MIN_TESTS deliberately."
        echo "FINDINGS: 1"
        return 1
    fi

    echo "Coverage surface: ${files} file(s) measured, ${excluded} of ${records} file(s) excluded by the ignore regex, ${tests_run} test(s) executed (minimum ${MIN_TESTS})."

    local pct_int="${line_pct%%.*}"
    local branch_msg=""
    if [[ "$branch_pct" != "-" ]]; then
        branch_msg=", Branch coverage is ${branch_pct}%"
    fi

    if [[ -z "$pct_int" ]]; then
        pct_int=0
    fi

    if (( pct_int < TARGET_PCT )); then
        local deficit=$(( TARGET_PCT - pct_int ))
        echo "WARN: Line coverage is ${line_pct}% (target ${TARGET_PCT}%, deficit ${deficit}%)${branch_msg}."
        echo "FINDINGS: ${deficit}"
        return 1
    fi

    echo "check-coverage OK: Line coverage is ${line_pct}% (>= ${TARGET_PCT}%)${branch_msg}."
    echo "FINDINGS: 0"
    return 0
}

SELF_TEST_FAILURES=0
SELF_TEST_CASES=0

# self_test_case <label> <expected exit> <expected stdout substring> <command...>
#
# Runs one fixture case and records a failure when the exit code or the expected
# text differs. Always returns 0 so `set -e` does not abort the remaining cases.
self_test_case() {
    local label="$1" want_exit="$2" want_text="$3"
    shift 3
    local output exit_code
    if output="$("$@" 2>&1)"; then
        exit_code=0
    else
        exit_code=$?
    fi
    SELF_TEST_CASES=$((SELF_TEST_CASES + 1))
    if [[ "$exit_code" != "$want_exit" ]]; then
        printf 'self-test FAIL [%s]: exit %s, expected %s\n%s\n' "$label" "$exit_code" "$want_exit" "$output" >&2
        SELF_TEST_FAILURES=$((SELF_TEST_FAILURES + 1))
        return 0
    fi
    if [[ -n "$want_text" && "$output" != *"$want_text"* ]]; then
        printf 'self-test FAIL [%s]: output does not contain %q\n%s\n' "$label" "$want_text" "$output" >&2
        SELF_TEST_FAILURES=$((SELF_TEST_FAILURES + 1))
        return 0
    fi
    printf 'self-test ok [%s]\n' "$label"
    return 0
}

# self_test_quiet <label> <unwanted text> <command...>
#
# Records a failure when the command's combined output contains <unwanted text>,
# so a diagnostic that must never reach the log (an awk escape warning) fails
# the self-test instead of being read past. Always returns 0.
self_test_quiet() {
    local label="$1" unwanted="$2"
    shift 2
    local output
    output="$("$@" 2>&1 || true)"
    SELF_TEST_CASES=$((SELF_TEST_CASES + 1))
    if [[ "$output" == *"$unwanted"* ]]; then
        printf 'self-test FAIL [%s]: output contains %q\n%s\n' "$label" "$unwanted" "$output" >&2
        SELF_TEST_FAILURES=$((SELF_TEST_FAILURES + 1))
        return 0
    fi
    printf 'self-test ok [%s]\n' "$label"
    return 0
}

# Hermetic fixture proof: every rule above gets a report that only the rule can
# explain, so deleting a rule (a default exclusion, the zero-surface guard, the
# test-count guard) turns this mode red instead of leaving a green gate that
# proves nothing.
run_self_test() {
    local tmp
    tmp="$(mktemp -d)"
    # shellcheck disable=SC2064 # expand now: the local is gone when the trap fires
    trap "rm -rf '$tmp'" EXIT

    cat > "$tmp/mixed.lcov" <<'LCOV'
SF:/w/src/lib.rs
LF:100
LH:74
BRF:20
BRH:13
end_of_record
SF:/w/crates/app/tests/it.rs
LF:50
LH:50
end_of_record
SF:/w/tests/root.rs
LF:10
LH:10
end_of_record
SF:/w/crates/app/tests/fixtures/data.rs
LF:5
LH:5
end_of_record
SF:/w/vendor/dep/src/lib.rs
LF:40
LH:40
end_of_record
SF:/home/me/.cargo/registry/src/index.crates.io-1/dep/src/lib.rs
LF:20
LH:20
end_of_record
LCOV
    printf '   Summary [   0.912s] 42 tests run: 42 passed, 0 skipped\n' > "$tmp/run.txt"
    # The same summary as CI captures it: nextest bolds the counts, and the
    # SGR sequences sit between the number and ` tests run`.
    printf '     \033[32;1m     Summary\033[0m [ 530.340s] \033[1m2490\033[0m tests run: \033[1m2490\033[0m \033[32;1mpassed\033[0m, \033[1m3\033[0m \033[33;1mskipped\033[0m\n' > "$tmp/ansi.txt"

    # A `*_tests.rs` module beside a path that only a wildcard-mangled `\.`
    # would exclude: the literal dot keeps `thing_testsXrs` on the measured
    # surface (110 lines, 10 hit), the wildcard drops it and reports 100.00%.
    cat > "$tmp/literal_dot.lcov" <<'LCOV'
SF:/w/src/keep.rs
LF:10
LH:10
end_of_record
SF:/w/src/thing_tests.rs
LF:90
LH:0
end_of_record
SF:/w/src/thing_testsXrs
LF:100
LH:0
end_of_record
LCOV

    cat > "$tmp/below.lcov" <<'LCOV'
SF:/w/src/lib.rs
LF:100
LH:65
end_of_record
LCOV

    cat > "$tmp/at_target.lcov" <<'LCOV'
SF:/w/src/lib.rs
LF:10
LH:7
end_of_record
LCOV

    cat > "$tmp/all_excluded.lcov" <<'LCOV'
SF:/w/tests/only.rs
LF:10
LH:10
end_of_record
LCOV

    cat > "$tmp/no_lines.lcov" <<'LCOV'
SF:/w/src/lib.rs
BRF:20
BRH:13
end_of_record
LCOV

    : > "$tmp/silent.txt"

    # Default surface: 100 measured lines at 74.00%; the five test-only/vendored
    # records (tests, root tests, fixtures, vendor, registry) are excluded and the
    # 42 executed tests are read from the run summary.
    self_test_case "default exclusion" 0 "Coverage surface: 1 file(s) measured, 5 of 6 file(s) excluded by the ignore regex, 42 test(s) executed (minimum 1)." \
        env DO_HARNESS_COVERAGE_IGNORE= DO_HARNESS_COVERAGE_MIN_TESTS= bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/run.txt"
    self_test_case "default percentage" 0 "check-coverage OK: Line coverage is 74.00% (>= 70%), Branch coverage is 65.00%." \
        env DO_HARNESS_COVERAGE_IGNORE= DO_HARNESS_COVERAGE_MIN_TESTS= bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/run.txt"

    # Removing the exclusion changes the denominator (225 lines, 88.44%), so a
    # silently deleted default rule cannot leave both runs identical.
    self_test_case "flag replaces the default regex" 0 "Coverage surface: 6 file(s) measured, 0 of 6 file(s) excluded by the ignore regex, 42 test(s) executed (minimum 1)." \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/run.txt" --ignore-filename-regex '^$'
    self_test_case "override percentage" 0 "Line coverage is 88.44%" \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/run.txt" --ignore-filename-regex '^$'
    self_test_case "env override" 0 "0 of 6 file(s) excluded" \
        env DO_HARNESS_COVERAGE_IGNORE='^$' bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/run.txt"

    # Zero measured surface fails closed rather than printing a percentage.
    self_test_case "all rows excluded fails closed" 1 "the report measured zero lines" \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/all_excluded.lcov" "$tmp/run.txt"
    self_test_case "no line records fails closed" 1 "the report measured zero lines" \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/no_lines.lcov" "$tmp/run.txt"

    printf 'example: 42 tests run\n' > "$tmp/noise.txt"
    printf 'Summary [ 0.01s] 0 tests run: 0 passed\nexample: 42 tests run\n' > "$tmp/zero.txt"
    self_test_case "unrelated text cannot supply a count" 1 "could not read the executed-test count" \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/noise.txt"
    self_test_case "unrelated text cannot mask zero tests" 1 "0 test(s) executed" \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/zero.txt" --min-tests 1

    # The executed-test guard: unreadable and below-minimum counts both fail.
    self_test_case "unreadable test count fails closed" 1 "could not read the executed-test count" \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/silent.txt"
    self_test_case "below minimum fails closed" 1 "below the required minimum of 500" \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/run.txt" --min-tests 500

    # The count must survive the styling CI captures, and the value read from a
    # decorated summary must still be the number that is compared: a regex that
    # only tolerated trailing escapes would report a pass and compare nothing.
    self_test_case "ansi-decorated count is read" 0 "2490 test(s) executed (minimum 1)." \
        env DO_HARNESS_COVERAGE_IGNORE= DO_HARNESS_COVERAGE_MIN_TESTS= bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/ansi.txt"
    self_test_case "ansi-decorated count is compared" 1 "2490 test(s) executed, below the required minimum of 2491" \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/ansi.txt" --min-tests 2491

    # The regex reaches awk as data, so an escaped dot keeps its literal meaning
    # and prints no escape warning. A `-v` hand-off turns `\.` into a wildcard
    # (the `thing_testsXrs` row is dropped and the verdict claims 100.00%) and
    # prints `awk: warning: escape sequence`.
    self_test_case "escaped dot keeps its literal meaning" 1 "Coverage surface: 2 file(s) measured, 1 of 3 file(s) excluded by the ignore regex, 42 test(s) executed (minimum 1)." \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/literal_dot.lcov" "$tmp/run.txt"
    self_test_quiet "default regex prints no awk escape warning" "awk: warning" \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/run.txt"
    self_test_quiet "override regex prints no awk escape warning" "awk: warning" \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/mixed.lcov" "$tmp/run.txt" --ignore-filename-regex '\.rs$'

    # The threshold itself: at target passes, below target reports the deficit.
    self_test_case "at target passes" 0 "check-coverage OK: Line coverage is 70.00% (>= 70%)." \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/at_target.lcov" "$tmp/run.txt"
    self_test_case "below target reports the deficit" 1 "WARN: Line coverage is 65.00% (target 70%, deficit 5%)." \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/below.lcov" "$tmp/run.txt"
    self_test_case "below target keeps the ratchet number" 1 "FINDINGS: 5" \
        env DO_HARNESS_COVERAGE_IGNORE= bash "$SELF" measure "$tmp/below.lcov" "$tmp/run.txt"

    if (( SELF_TEST_FAILURES > 0 )); then
        echo "check-coverage self-test FAILED: ${SELF_TEST_FAILURES} of ${SELF_TEST_CASES} case(s) regressed."
        return 1
    fi
    echo "check-coverage self-test OK: ${SELF_TEST_CASES} case(s) proved."
    return 0
}

if [[ "$MODE" == "self-test" ]]; then
    if run_self_test; then
        exit 0
    fi
    exit 1
fi

if [[ "$MODE" == "measure" ]]; then
    if (( ${#MEASURE_ARGS[@]} != 2 )); then
        echo "check-coverage.sh: measure needs <lcov.info> and <run-output>" >&2
        exit 2
    fi
    if judge_report "${MEASURE_ARGS[0]}" "${MEASURE_ARGS[1]}"; then
        exit 0
    fi
    exit 1
fi

cd "$TARGET_DIR"

# The proving modes gate on the coverage toolchain before the inventory: the
# inventory is informational, so a missing cargo-llvm-cov/nextest must report
# its own pinned FAIL/SKIP message rather than being shadowed by an inventory
# tool message (the inventory's own python3 policy applies once the coverage
# toolchain is present).
if [[ "$MODE" != "inventory" ]]; then
    if ! command -v cargo-llvm-cov >/dev/null 2>&1 || ! command -v cargo-nextest >/dev/null 2>&1; then
        if require_tools; then
            echo "FAIL: cargo-llvm-cov and cargo-nextest are required when CI=true or DO_HARNESS_REQUIRE_TOOLS=1."
            exit 1
        fi
        echo "SKIP: cargo-llvm-cov or cargo-nextest not installed; skipping coverage check (cargo install cargo-llvm-cov cargo-nextest --locked)."
        exit 0
    fi
fi

print_inventory

if [[ "$MODE" == "inventory" ]]; then
    exit 0
fi

if ! cov_output="$(cargo llvm-cov nextest --lcov --output-path lcov.info 2>&1)"; then
    echo "$cov_output"
    echo "FAIL: cargo llvm-cov nextest failed (fix the failing test run above, then re-run)."
    exit 1
fi

echo "$cov_output"

if [[ ! -f lcov.info ]]; then
    echo "FAIL: cargo llvm-cov reported success but produced no lcov.info (check --output-path and the coverage profile)."
    exit 1
fi

RUN_OUTPUT="$(mktemp)"
# shellcheck disable=SC2064 # expand now: the trap runs after this scope's locals are gone
trap "rm -f '$RUN_OUTPUT'" EXIT
printf '%s\n' "$cov_output" > "$RUN_OUTPUT"

judge_report "$PWD/lcov.info" "$RUN_OUTPUT"
