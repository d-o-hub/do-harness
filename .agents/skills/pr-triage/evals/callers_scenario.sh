#!/usr/bin/env bash
# pr-triage caller-check scenario: the reproduction behind the review gap in
# .agents/skills/pr-triage/references/review-contract.md (caller checks).
#
# Proves, against a real git repository, that
#   - a consumer left behind by a renamed export is found from the reviewed base
#     and head commit ids while the base is checked out and unrelated local edits
#     sit in the working tree, and that the working tree is left unchanged;
#   - a corrected import, an unrelated same-name export and an alias that keeps
#     the old name exported produce no blocking finding;
#   - a missing head object, a capped result set and a head that moved after the
#     evidence was taken are reported as explicit coverage limitations.
#
# Residue (key=value summaries plus the raw TSV evidence) is written under the
# residue root, which is what the grader's assertions read.
#
# Usage: callers_scenario.sh <residue-root> <skill-dir>
set -euo pipefail

root="${1:?usage: callers_scenario.sh <residue-root> <skill-dir>}"
skill="${2:?usage: callers_scenario.sh <residue-root> <skill-dir>}"
callers="$skill/scripts/callers.sh"
repo="$root/callers_repo"

row_count() { # <label> <kind> <tsv>
  awk -F'\t' -v label="$1" -v kind="$2" \
    '$1 == "evidence" && $2 == label && $6 == kind' "$3" | wc -l | tr -d ' '
}

first_location() { # <label> <kind> <tsv> -> path:line
  awk -F'\t' -v label="$1" -v kind="$2" \
    '$1 == "evidence" && $2 == label && $6 == kind { printf "%s:%s", $4, $5; exit }' "$3"
}

limit_kinds() { # <tsv> -> comma list of limit kinds, or none
  awk -F'\t' '$1 == "limit" { print $2 }' "$1" | paste -sd, - | sed 's/^$/none/'
}

summary_value() { # <key> <tsv>
  awk -F'\t' -v key="$1" '$1 == "summary" {
      for (i = 3; i <= NF; i++) {
        split($i, kv, "=")
        if (kv[1] == key) { print kv[2] }
      }
      exit
    }' "$2"
}

rm -rf "$repo"
mkdir -p "$repo/src"
cd "$repo"
git init -q -b main
git config user.email "eval@example.com"
git config user.name "Eval"

# Base: the exported symbol parseOld, plus a neighbouring file neither revision
# names, so the evidence has something it must keep out of the review context.
cat > src/api.ts <<'TS'
export function parseOld(input: string): string {
  return input;
}
TS
awk 'BEGIN { for (i = 1; i <= 40; i++) printf "export const unrelatedEntry%d = 0;\n", i }' \
  > src/unrelated.ts
git add src/api.ts src/unrelated.ts
git commit -q -m base
base_sha="$(git rev-parse HEAD)"

# The reviewed head: the export is renamed and the PR adds a consumer that still
# imports the old name.
git switch -qc stale
cat > src/api.ts <<'TS'
export function parseNew(input: string): string {
  return input;
}
TS
cat > src/consumer.ts <<'TS'
import { parseOld } from "./api";

export const parsed = parseOld(process.argv[2] ?? "");
TS
git add src/api.ts src/consumer.ts
git commit -q -m stale
stale_head="$(git rev-parse HEAD)"

# Corrected: the consumer imports the new name, and an unrelated module exports
# a symbol that happens to carry the old name.
git switch -qc corrected "$base_sha"
cat > src/api.ts <<'TS'
export function parseNew(input: string): string {
  return input;
}
TS
cat > src/consumer.ts <<'TS'
import { parseNew } from "./api";

export const parsed = parseNew(process.argv[2] ?? "");
TS
cat > src/legacy.ts <<'TS'
export function parseOld(input: string): string {
  return input;
}
TS
git add src/api.ts src/consumer.ts src/legacy.ts
git commit -q -m corrected
corrected_head="$(git rev-parse HEAD)"

# Aliased: the rename keeps the old name exported, so an unchanged caller still
# resolves.
git switch -qc aliased "$base_sha"
cat > src/api.ts <<'TS'
export function parseNew(input: string): string {
  return input;
}

export { parseNew as parseOld };
TS
cat > src/consumer.ts <<'TS'
import { parseOld } from "./api";

export const parsed = parseOld(process.argv[2] ?? "");
TS
git add src/api.ts src/consumer.ts
git commit -q -m aliased
alias_head="$(git rev-parse HEAD)"

# The reviewer's checkout: the base, with unrelated local work in it.
git switch -q main
printf '// local work in progress, in neither revision\n' >> src/api.ts
printf 'local scratch notes\n' > src/local_wip.txt

branch_before="$(git rev-parse --abbrev-ref HEAD)"
status_before="$(git status --porcelain=v1 --untracked-files=all | sort)"
diff_before="$(git diff)"

# The reproduction: a working-tree search cannot see a caller that only exists
# on the reviewed head, while a tree-scoped search can.
set +e
worktree_files="$(git grep -lF -e parseOld | sort | paste -sd, -)"
base_tree_files="$(git grep -lF -e parseOld "$base_sha" -- | sed 's/^[0-9a-f]\{40\}://' | sort | paste -sd, -)"
head_tree_files="$(git grep -lF -e parseOld "$stale_head" -- | sed 's/^[0-9a-f]\{40\}://' | sort | paste -sd, -)"
set -e
found_in_worktree=no
case "$worktree_files" in
  *src/consumer.ts*) found_in_worktree=yes ;;
esac
found_at_head=no
case "$head_tree_files" in
  *src/consumer.ts*) found_at_head=yes ;;
esac
{
  printf 'worktree_files=%s\n' "${worktree_files:-none}"
  printf 'base_tree_files=%s\n' "${base_tree_files:-none}"
  printf 'head_tree_files=%s\n' "${head_tree_files:-none}"
  printf 'stale_consumer=src/consumer.ts\n'
  printf 'stale_consumer_found_in_worktree=%s\n' "$found_in_worktree"
  printf 'stale_consumer_found_at_head=%s\n' "$found_at_head"
} > "$root/callers_gap.summary"

set +e
"$callers" --base "$base_sha" --head "$stale_head" --name parseOld \
  > "$root/callers_stale.tsv" 2> "$root/callers_stale.err"
stale_exit=$?
set -e

# The check must not disturb the checkout it ran in.
branch_after="$(git rev-parse --abbrev-ref HEAD)"
status_after="$(git status --porcelain=v1 --untracked-files=all | sort)"
diff_after="$(git diff)"
unchanged=no
if [ "$branch_before" = "$branch_after" ] && [ "$status_before" = "$status_after" ] && \
  [ "$diff_before" = "$diff_after" ]; then
  unchanged=yes
fi
{
  printf 'unchanged=%s\n' "$unchanged"
  printf 'branch=%s\n' "$branch_after"
  printf 'dirty_entries=%s\n' "$(printf '%s\n' "$status_after" | grep -c . || true)"
} > "$root/callers_worktree.summary"

stale_head_id="$(summary_value head "$root/callers_stale.tsv")"
head_is_commit_id=no
case "$stale_head_id" in
  ''|*[!0-9a-f]*) ;;
  *) if [ "${#stale_head_id}" -eq 40 ]; then head_is_commit_id=yes; fi ;;
esac
{
  printf 'exit=%s\n' "$stale_exit"
  printf 'base=%s\n' "$(summary_value base "$root/callers_stale.tsv")"
  printf 'head=%s\n' "$stale_head_id"
  printf 'limits=%s\n' "$(limit_kinds "$root/callers_stale.tsv")"
  printf 'base_declarations=%s\n' "$(row_count base declaration "$root/callers_stale.tsv")"
  printf 'head_references=%s\n' "$(row_count head reference "$root/callers_stale.tsv")"
  printf 'head_aliases=%s\n' "$(row_count head alias "$root/callers_stale.tsv")"
  printf 'caller=%s\n' "$(first_location head reference "$root/callers_stale.tsv")"
  printf 'head_is_commit_id=%s\n' "$head_is_commit_id"
  printf 'outcome=blocking\n'
  printf 'reason=stale-reference-at-head\n'
} > "$root/callers_stale.summary"

# Corrected import and an unrelated same-name export: no blocking finding.
set +e
"$callers" --base "$base_sha" --head "$corrected_head" --name parseOld \
  > "$root/callers_corrected.tsv" 2> "$root/callers_corrected.err"
corrected_exit=$?
set -e
{
  printf 'exit=%s\n' "$corrected_exit"
  printf 'head=%s\n' "$(summary_value head "$root/callers_corrected.tsv")"
  printf 'limits=%s\n' "$(limit_kinds "$root/callers_corrected.tsv")"
  printf 'head_references=%s\n' "$(row_count head reference "$root/callers_corrected.tsv")"
  printf 'unrelated_same_name_export=%s\n' \
    "$(first_location head declaration "$root/callers_corrected.tsv")"
  printf 'outcome=no-blocking-finding\n'
  printf 'reason=no-reference-to-the-old-name-at-head\n'
} > "$root/callers_corrected.summary"

# Renamed export reached through an alias: the caller still resolves.
set +e
"$callers" --base "$base_sha" --head "$alias_head" --name parseOld \
  > "$root/callers_alias.tsv" 2> "$root/callers_alias.err"
alias_exit=$?
set -e
{
  printf 'exit=%s\n' "$alias_exit"
  printf 'head=%s\n' "$(summary_value head "$root/callers_alias.tsv")"
  printf 'limits=%s\n' "$(limit_kinds "$root/callers_alias.tsv")"
  printf 'head_references=%s\n' "$(row_count head reference "$root/callers_alias.tsv")"
  printf 'alias=%s\n' "$(first_location head alias "$root/callers_alias.tsv")"
  printf 'caller=%s\n' "$(first_location head reference "$root/callers_alias.tsv")"
  printf 'outcome=no-blocking-finding\n'
  printf 'reason=alias-preserves-the-exported-name\n'
} > "$root/callers_alias.summary"

# Coverage limitations: a missing head object, a capped result set, and a head
# that moved after the evidence was taken (force-push) each fail the check open
# with an explicit reason instead of reading as compatibility.
set +e
"$callers" --base "$base_sha" --head 0123456789012345678901234567890123456789 \
  --name parseOld > "$root/callers_missing.tsv" 2> "$root/callers_missing.err"
missing_exit=$?
"$callers" --base "$base_sha" --head "$stale_head" --name parseOld --max-results 1 \
  > "$root/callers_capped.tsv" 2> "$root/callers_capped.err"
capped_exit=$?
set -e

# Rewrite the reviewed head without a checkout: the branch moves to a new commit
# with the same tree and parent, which is what a force-push does to the revision
# the evidence was taken for. The working tree stays on the base, untouched.
forced_head="$(printf 'stale, force-pushed\n' | git commit-tree 'stale^{tree}' -p "$base_sha")"
git update-ref refs/heads/stale "$forced_head" "$stale_head"
set +e
"$callers" --base "$base_sha" --head "$forced_head" --name parseOld \
  --expect-head "$stale_head" > "$root/callers_moved.tsv" 2> "$root/callers_moved.err"
moved_exit=$?
"$callers" --base "$base_sha" --head "$forced_head" --name parseOld \
  > "$root/callers_fresh.tsv" 2> "$root/callers_fresh.err"
fresh_exit=$?
set -e

heads_differ=no
if [ "$stale_head" != "$forced_head" ]; then
  heads_differ=yes
fi

{
  printf 'missing_object_exit=%s\n' "$missing_exit"
  printf 'missing_object_limit=%s\n' "$(limit_kinds "$root/callers_missing.tsv")"
  printf 'missing_object_head=%s\n' "$(summary_value head "$root/callers_missing.tsv")"
  printf 'capped_exit=%s\n' "$capped_exit"
  printf 'capped_limit=%s\n' "$(limit_kinds "$root/callers_capped.tsv")"
  printf 'capped_matches=%s\n' "$(summary_value matches "$root/callers_capped.tsv")"
  printf 'moved_head_exit=%s\n' "$moved_exit"
  printf 'moved_head_limit=%s\n' "$(limit_kinds "$root/callers_moved.tsv")"
  printf 'moved_head_stale=%s\n' "$stale_head"
  printf 'moved_head_fresh=%s\n' "$forced_head"
  printf 'heads_differ=%s\n' "$heads_differ"
  printf 'fresh_exit=%s\n' "$fresh_exit"
  printf 'fresh_head=%s\n' "$(summary_value head "$root/callers_fresh.tsv")"
} > "$root/callers_coverage.summary"
