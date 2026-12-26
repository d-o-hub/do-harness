#!/usr/bin/env bash
# Bounded caller evidence for a changed public signature or export.
#
# references/review-contract.md requires a caller check for every changed public
# signature or export. This script is the deterministic evidence half: it
# resolves the reviewed revisions to immutable commit IDs, proves both trees are
# present locally, and searches each tree with `git grep` bound to that tree. It
# never reads the working tree, never switches a branch and never writes the
# index, so a dirty checkout or a reviewer's unrelated local work cannot enter
# the evidence.
#
# It reports locations, never a verdict: whether a match is a breakage is a
# review judgment taken by inspecting the matched import, declaration or call
# against both revisions. A zero-match tree proves nothing, and an incomplete
# search is a coverage limitation the caller must report, not compatibility.
#
# Usage: callers.sh --base <rev> --head <rev> --name <symbol> [--name <symbol>]...
#                   [--max-results <n>] [--expect-head <sha>]
# Output (TSV):
#   evidence<TAB><base|head><TAB><commit><TAB><path><TAB><line><TAB><kind><TAB><excerpt>
#   count<TAB><base|head><TAB><commit><TAB><name><TAB>declaration=<n><TAB>alias=<n><TAB>reference=<n>
#   limit<TAB><missing_object|unresolved_revision|capped|head_moved|unparsed_match><TAB><detail>
#   summary<TAB><COMPLETE|INCOMPLETE><TAB>base=<sha|none><TAB>head=<sha|none><TAB>names=<n><TAB>matches=<n><TAB>limits=<n>
# Exit: 0 complete evidence, 2 incomplete (never compatible), 3 unusable input.
set -euo pipefail

usage='usage: callers.sh --base <rev> --head <rev> --name <symbol> [--name <symbol>]... [--max-results <n>] [--expect-head <sha>]'

base_rev=""
head_rev=""
expect_head=""
max_results=50
names=()

die() {
  printf 'callers.sh: %s\n%s\n' "$1" "$usage" >&2
  exit 3
}

need_value() { # <flag> <remaining-count>
  [ "$2" -ge 2 ] || die "$1 needs a value"
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --base)
      need_value "$1" "$#"
      base_rev="$2"
      shift 2
      ;;
    --head)
      need_value "$1" "$#"
      head_rev="$2"
      shift 2
      ;;
    --name)
      need_value "$1" "$#"
      [ -n "$2" ] || die "--name needs a non-empty symbol"
      names+=("$2")
      shift 2
      ;;
    --max-results)
      need_value "$1" "$#"
      max_results="$2"
      shift 2
      ;;
    --expect-head)
      need_value "$1" "$#"
      expect_head="$2"
      shift 2
      ;;
    *)
      die "unknown argument $1"
      ;;
  esac
done

[ -n "$base_rev" ] || die "--base is required"
[ -n "$head_rev" ] || die "--head is required"
[ "${#names[@]}" -gt 0 ] || die "at least one --name is required"
case "$max_results" in
  ''|*[!0-9]*) die '--max-results needs a positive integer' ;;
esac
[ "$max_results" -ge 1 ] || die '--max-results needs a positive integer'

command -v git >/dev/null 2>&1 || die "git is not installed"
git rev-parse --git-dir >/dev/null 2>&1 || die "not inside a git work tree"

limits=()
limit() { # <kind> <detail>
  limits+=("$1")
  printf 'limit\t%s\t%s\n' "$1" "$2"
}

# Resolves one side to an immutable commit id, recording why it cannot.
# Sets `resolved` (empty when unusable) instead of printing, so the limit rows
# stay in the report rather than being captured with the id.
resolved=""
resolve() { # <label> <rev>
  local label="$1" rev="$2" sha
  resolved=""
  if sha="$(git rev-parse --verify --quiet "$rev^{commit}" 2>/dev/null)" && [ -n "$sha" ]; then
    if git cat-file -e "$sha^{commit}" 2>/dev/null; then
      resolved="$sha"
      return 0
    fi
    limit missing_object "$label:$sha"
    return 0
  fi
  case "$rev" in
    *[!0-9a-f]*|'') limit unresolved_revision "$label:$rev" ;;
    *) limit missing_object "$label:$rev" ;;
  esac
}

resolve base "$base_rev"
base_sha="$resolved"
resolve head "$head_rev"
head_sha="$resolved"

# The reviewed head is an identity, not a moving name: evidence taken for one
# head never validates another (a force-push invalidates it).
if [ -n "$expect_head" ] && [ -n "$head_sha" ]; then
  expect_sha="$(git rev-parse --verify --quiet "$expect_head^{commit}" 2>/dev/null || true)"
  if [ -z "$expect_sha" ]; then
    case "$head_sha" in
      "$expect_head"*) ;;
      *) limit head_moved "expected=$expect_head resolved=$head_sha" ;;
    esac
  elif [ "$expect_sha" != "$head_sha" ]; then
    limit head_moved "expected=$expect_sha resolved=$head_sha"
  fi
fi

tmpdir="$(mktemp -d)"
trap 'rm -rf "$tmpdir"' EXIT

# Escapes ERE metacharacters so a symbol is matched literally by the classifier.
ere_escape() {
  printf '%s' "$1" | sed 's/[][\\.^$*+?(){}|]/\\&/g'
}

# Labels a matching line by the construct it most likely is. The label is a
# navigation aid for the reviewer, not proof about the construct.
classify() { # <escaped-name> <line-content>
  local name="$1" text="$2"
  if grep -Eq "(^|[^[:alnum:]_])as[[:space:]]+${name}([^[:alnum:]_]|$)" <<< "$text"; then
    printf 'alias'
  elif grep -Eq "(^|[[:space:]])(fn|struct|enum|trait|type|const|static|mod|function|class|interface|def|let|var|macro_rules!)[[:space:]]+${name}([^[:alnum:]_]|$)" <<< "$text"; then
    printf 'declaration'
  else
    printf 'reference'
  fi
}

matches=0
search_tree() { # <label> <sha> <name>
  local label="$1" sha="$2" name="$3"
  local out="$tmpdir/out" err="$tmpdir/err" code total row path num text kind excerpt
  local escaped declarations aliases references
  escaped="$(ere_escape "$name")"
  declarations=0
  aliases=0
  references=0
  : > "$out"
  set +e
  git grep -n -I -F --no-color -e "$name" "$sha" -- > "$out" 2> "$err"
  code=$?
  set -e
  case "$code" in
    0) ;;
    1) ;;
    *)
      limit grep_error "$label:$name:$(head -n 1 "$err" | tr '\t' ' ')"
      printf 'count\t%s\t%s\t%s\tdeclaration=0\talias=0\treference=0\n' \
        "$label" "$sha" "$name"
      return 0
      ;;
  esac
  total="$(wc -l < "$out" | tr -d ' ')"
  if [ "$total" -gt "$max_results" ]; then
    limit capped "$label:$name:total=$total:reported=$max_results"
  fi
  while IFS= read -r row; do
    [ -n "$row" ] || continue
    # `git grep` prefixes every match with the tree it searched.
    row="${row#"$sha":}"
    path="${row%%:*}"
    row="${row#*:}"
    num="${row%%:*}"
    text="${row#*:}"
    case "$num" in
      ''|*[!0-9]*)
        limit unparsed_match "$label:$path"
        continue
        ;;
    esac
    kind="$(classify "$escaped" "$text")"
    case "$kind" in
      declaration) declarations=$((declarations + 1)) ;;
      alias) aliases=$((aliases + 1)) ;;
      *) references=$((references + 1)) ;;
    esac
    excerpt="$(printf '%s' "$text" | tr '\t' ' ' | cut -c1-160)"
    printf 'evidence\t%s\t%s\t%s\t%s\t%s\t%s\n' \
      "$label" "$sha" "$path" "$num" "$kind" "$excerpt"
    matches=$((matches + 1))
  done < <(head -n "$max_results" "$out")
  printf 'count\t%s\t%s\t%s\tdeclaration=%s\talias=%s\treference=%s\n' \
    "$label" "$sha" "$name" "$declarations" "$aliases" "$references"
}

for name in "${names[@]}"; do
  if [ -n "$base_sha" ]; then
    search_tree base "$base_sha" "$name"
  fi
  if [ -n "$head_sha" ]; then
    search_tree head "$head_sha" "$name"
  fi
done

if [ "${#limits[@]}" -eq 0 ]; then
  printf 'summary\tCOMPLETE\tbase=%s\thead=%s\tnames=%s\tmatches=%s\tlimits=0\n' \
    "${base_sha:-none}" "${head_sha:-none}" "${#names[@]}" "$matches"
  exit 0
fi
printf 'summary\tINCOMPLETE\tbase=%s\thead=%s\tnames=%s\tmatches=%s\tlimits=%s\n' \
  "${base_sha:-none}" "${head_sha:-none}" "${#names[@]}" "$matches" "${#limits[@]}"
exit 2
