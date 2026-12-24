#!/usr/bin/env bash
# release-derive.sh — standalone release version derivation (#917).
#
# A dependency-free port of `do-harness release next` and
# `do-harness release eligible`: the same derivation policy — the version
# source, the basis tag, conventional-commit classification, the bump table,
# and the pending-release gate — as one bash file a repository copies next to
# its own workflows, without the do-harness CLI as a dependency (#917: the
# release automation must not require building the tool it releases). The
# native implementation in `crates/do-harness/src/release/` is the policy's
# home; `tests/release_derive_script.rs` pins this script to it on the same
# fixtures, so the two cannot drift apart silently.
#
# Usage:
#   release-derive.sh next [--ref REV] [--published TAGS] [--format text|json]
#   release-derive.sh eligible <release-worthy> <bump> [--force] [--format text|json]
#
# The version source is the first one found: a whole-file `VERSION` file, the
# `[workspace.package].version` of `Cargo.toml`, then its `[package].version`.
# A `do-harness.toml` `[release]` table is refused: that configuration is the
# CLI's contract, and a script that half-reads it would derive from a guess.
# The rename hold below names do-harness's shipped surface; a copying
# repository edits the two lists to name its own.

set -euo pipefail

# Internal directories whose renames never affect consumers.
INTERNAL_ROOTS=(tests docs plans .agents .claude .github scripts examples vendor)

# Shipped-surface prefixes whose renames are a consumer contract break.
SHIPPED_PREFIXES=(
  'crates/do-harness/src/commands' 'crates/do-harness/src/cli' 'crates/types'
  'integrations/npm' 'completions'
)

# Release-worthy commits a batch needs before it opens a proposal
# (the native `MIN_RELEASE_COMMITS`).
MIN_RELEASE_COMMITS=3

die() {
  printf 'release-derive: %s\n' "$1" >&2
  exit 1
}

usage() {
  sed -n '2,23p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
  exit "${1:-0}"
}

# ---------------------------------------------------------------- version ----

# True for `MAJOR.MINOR.PATCH` with canonical, no-leading-zero components.
is_version() {
  local value=$1 part
  [[ $value == *.*.* ]] || return 1
  local IFS=.
  read -r -a parts <<<"$value"
  [[ ${#parts[@]} -eq 3 ]] || return 1
  for part in "${parts[@]}"; do
    [[ $part =~ ^(0|[1-9][0-9]*)$ ]] || return 1
  done
}

# The looser tag grammar: `v<digits>.<digits>.<digits>`.
is_tag() {
  local value=$1
  [[ $value =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
}

require_version() {
  local value=$1 origin=$2
  is_version "$value" ||
    die "'$value' is not a MAJOR.MINOR.PATCH version (from $origin)"
}

# Component-wise numeric comparison, the port of the native `less`.
version_less() {
  local left=$1 right=$2
  local a b IFS=.
  read -r -a a <<<"$left"
  read -r -a b <<<"$right"
  for i in 0 1 2; do
    ((10#${a[i]} < 10#${b[i]})) && return 0
    ((10#${a[i]} > 10#${b[i]})) && return 1
  done
  return 1
}

# The version one bump above `current`; `current` itself for every hold.
next_version() {
  local current=$1 bump=$2
  local IFS=.
  read -r -a parts <<<"$current"
  case $bump in
    major) printf '%d.0.0' $((parts[0] + 1)) ;;
    minor) printf '%d.%d.0' "${parts[0]}" $((parts[1] + 1)) ;;
    patch) printf '%d.%d.%d' "${parts[0]}" "${parts[1]}" $((parts[2] + 1)) ;;
    *) printf '%s' "$current" ;;
  esac
}

# True when the comma-separated list contains `want` exactly.
list_has() {
  local list=${1// /} want=$2 item
  local IFS=,
  read -r -a items <<<"$list"
  for item in "${items[@]}"; do
    [[ $item == "$want" ]] && return 0
  done
  return 1
}

# ----------------------------------------------------------- version source ---

# The current version, from the first source the tree declares.
current_version() {
  local version
  if [[ -f "$ROOT/do-harness.toml" ]] &&
    grep -Eq '^\[release\]' "$ROOT/do-harness.toml"; then
    die 'do-harness.toml declares a [release] table: use the do-harness CLI, whose version source this script does not guess'
  fi
  if [[ -f "$ROOT/VERSION" ]]; then
    version=$(tr -d '\r' <"$ROOT/VERSION" | awk '{$1=$1};1')
    if [[ -n $version ]]; then
      require_version "$version" 'the VERSION file'
      printf '%s' "$version"
      return
    fi
  fi
  if [[ -f "$ROOT/Cargo.toml" ]]; then
    version=$(toml_version 'workspace.package')
    if [[ -z $version ]]; then
      version=$(toml_version 'package')
    fi
    if [[ -n $version ]]; then
      require_version "$version" 'the release version in Cargo.toml'
      printf '%s' "$version"
      return
    fi
    die "cannot read a version from $ROOT/Cargo.toml"
  fi
  die "cannot read a version source in $ROOT: declare a VERSION file or a Cargo.toml version"
}

# The `version = "…"` of one Cargo.toml table, or empty.
toml_version() {
  awk -v table="[$1]" '
    /^[ \t]*\[/ { section = $0; gsub(/[ \t]/, "", section) }
    section == table && /^[ \t]*version[ \t]*=/ {
      sub(/^[ \t]*version[ \t]*=[ \t]*/, "")
      gsub(/"/, "")
      print
      exit
    }
  ' "$ROOT/Cargo.toml"
}

# --------------------------------------------------------------------- git ----

git_out() {
  local out
  out=$(git -C "$ROOT" "$@") ||
    die "git $* failed in $ROOT: $(printf '%s' "$out" | tr -d '\n')"
  printf '%s' "$out"
}

ref_resolves() {
  git -C "$ROOT" rev-parse --verify --quiet "$1^{commit}" >/dev/null 2>&1
}

tag_exists() {
  git -C "$ROOT" rev-parse -q --verify "refs/tags/$1" >/dev/null 2>&1
}

# The highest `vX.Y.Z` release tag reachable from `reference`.
latest_tag() {
  local reference=$1 tag best=''
  while IFS= read -r tag || [[ -n $tag ]]; do
    [[ -n $tag ]] || continue
    is_tag "$tag" || continue
    if [[ -z $best ]] || version_less "${best#v}" "${tag#v}"; then
      best=$tag
    fi
  done < <(git_out tag --merged "$reference" --list 'v[0-9]*')
  printf '%s' "$best"
}

conventional_type() {
  # Sets `C_TYPE`/`C_BANG` from an already-lowercased subject.
  local re='^([a-zA-Z]+)(\([^)]*\))?(!)?:'
  C_TYPE='' C_BANG=''
  [[ $1 =~ $re ]] || return 1
  C_TYPE=${BASH_REMATCH[1]}
  C_BANG=${BASH_REMATCH[3]}
}

# The flags of the commits in `range`, read whole before anything is decided.
classify() {
  local range=$1 record subject body lowered line
  BREAKING=false FEATURE=false FIX=false NONCONVENTIONAL=false
  RENAME_TRAILER=false RELEASE_WORTHY=0
  while IFS= read -r -d $'\x1e' record; do
    record=${record#$'\n'}
    [[ -n $record ]] || continue
    if [[ $record == *$'\x1f'* ]]; then
      subject=${record%%$'\x1f'*}
      body=${record#*$'\x1f'}
    else
      subject=$record
      body=''
    fi
    lowered=${subject,,}
    local worthy=false
    if conventional_type "$lowered"; then
      if [[ -n $C_BANG ]]; then
        BREAKING=true
        worthy=true
      else
        case $C_TYPE in
          feat) FEATURE=true; worthy=true ;;
          fix | perf) FIX=true; worthy=true ;;
        esac
      fi
    else
      NONCONVENTIONAL=true
      worthy=true
    fi
    while IFS= read -r line; do
      case $line in
        'BREAKING CHANGE:'* | 'BREAKING-CHANGE:'*)
          BREAKING=true
          worthy=true
          ;;
        'Rename-Confirmed:'*) RENAME_TRAILER=true ;;
      esac
    done <<<"$body"
    [[ $worthy == true ]] && RELEASE_WORTHY=$((RELEASE_WORTHY + 1))
  done < <(git_out log --no-merges --format='%s%x1f%b%x1e' "$range")
  return 0
}

# True for a path that can never carry shipped surface.
is_internal_path() {
  local path=$1 root
  case $path in
    *.md) return 0 ;;
  esac
  for root in "${INTERNAL_ROOTS[@]}"; do
    case $path in
      "$root"/*) return 0 ;;
    esac
  done
  return 1
}

# True for a path whose rename can break a consumer contract.
is_shipped_path() {
  local path=$1 prefix
  case $path in
    Cargo.toml | do-harness.toml | man/do-harness.1) return 0 ;;
    crates/*/Cargo.toml) return 0 ;;
  esac
  for prefix in "${SHIPPED_PREFIXES[@]}"; do
    case $path in
      "$prefix"/*) return 0 ;;
    esac
  done
  return 1
}

# Records the first unconfirmed rename of shipped surface in `range`.
detect_renames() {
  local range=$1 line rest old new
  RENAME_UNCONFIRMED=false
  RENAME_PATH=''
  while IFS= read -r line || [[ -n $line ]]; do
    [[ $line == R* ]] || continue
    rest=${line#R}
    [[ $rest == *$'\t'* ]] || continue
    rest=${rest#*$'\t'}
    old=${rest%%$'\t'*}
    new=${rest##*$'\t'}
    if is_internal_path "$old" && is_internal_path "$new"; then
      continue
    fi
    if is_shipped_path "$old" || is_shipped_path "$new"; then
      RENAME_UNCONFIRMED=true
      if [[ -z $RENAME_PATH ]]; then
        RENAME_PATH="$old -> $new"
      fi
    fi
  done < <(git_out log --no-merges --format=%H --name-status -M "$range")
  return 0
}

# The bump `current` earns from the classified range, per the policy table.
decide_bump() {
  local current=$1
  local IFS=.
  read -r -a parts <<<"$current"
  if ((parts[0] == 0 && parts[1] == 0)); then
    printf patch
    return
  fi
  if [[ $BREAKING == true ]]; then
    if ((parts[0] >= 1)); then
      printf major
    else
      printf minor
    fi
    return
  fi
  if [[ $FEATURE == true ]]; then
    printf minor
    return
  fi
  if [[ $FIX == true || $NONCONVENTIONAL == true ]]; then
    printf patch
    return
  fi
  printf none
}

json_escape() {
  local text=$1
  text=${text//\\/\\\\}
  text=${text//\"/\\\"}
  printf '%s' "$text"
}

render_derivation() {
  local format=$1
  if [[ $format == json ]]; then
    printf '{"current":"%s","basis":"%s","commits":%d,"release_worthy":%d,"breaking":%s,"feature":%s,"fix":%s,"nonconventional":%s,"rename_unconfirmed":%s,"rename_path":"%s","bump":"%s","next":"%s"}\n' \
      "$(json_escape "$CURRENT")" "$(json_escape "$BASIS")" "$COMMITS" \
      "$RELEASE_WORTHY" "$BREAKING" "$FEATURE" "$FIX" "$NONCONVENTIONAL" \
      "$RENAME_UNCONFIRMED" "$(json_escape "$RENAME_PATH")" "$BUMP" "$NEXT"
    return
  fi
  printf 'current=%s\nbasis=%s\ncommits=%s\nrelease_worthy=%s\nbreaking=%s\nfeature=%s\nfix=%s\nnonconventional=%s\nrename_unconfirmed=%s\nrename_path=%s\nbump=%s\nnext=%s\n' \
    "$CURRENT" "$BASIS" "$COMMITS" "$RELEASE_WORTHY" "$BREAKING" "$FEATURE" \
    "$FIX" "$NONCONVENTIONAL" "$RENAME_UNCONFIRMED" "$RENAME_PATH" "$BUMP" "$NEXT"
}

derive_next() {
  local reference=$1 published=${2-} published_set=${3-} format=$4
  ref_resolves "$reference" ||
    die "cannot resolve ref '$reference' as a commit in $ROOT"
  CURRENT=$(current_version)
  local basis
  basis=$(latest_tag "$reference")
  BASIS=${basis:-none}
  local range
  if [[ -n $basis ]]; then
    range="$basis..$reference"
  else
    range=$reference
  fi
  COMMITS=$(git_out rev-list --count "$range")
  classify "$range"
  detect_renames "$range"
  if [[ -n $basis ]]; then
    local tagged=${basis#v}
    if [[ $tagged != "$CURRENT" ]] && version_less "$CURRENT" "$tagged"; then
      die "the declared version $CURRENT is behind the newest release tag $basis; apply the bump first"
    fi
  fi
  if tag_exists "v$CURRENT"; then
    BUMP=$(decide_bump "$CURRENT")
  else
    BUMP=pending
  fi
  NEXT=$(next_version "$CURRENT" "$BUMP")
  if [[ $RENAME_UNCONFIRMED == true && $RENAME_TRAILER == true ]]; then
    BREAKING=true
    RELEASE_WORTHY=$((RELEASE_WORTHY + 1))
    if [[ $BUMP != pending ]]; then
      BUMP=$(decide_bump "$CURRENT")
      NEXT=$(next_version "$CURRENT" "$BUMP")
    fi
  fi
  if [[ $RENAME_UNCONFIRMED == true && $BREAKING != true ]]; then
    BUMP=held-rename
    NEXT=$CURRENT
  fi
  if [[ -n $basis && $published_set == true ]]; then
    case $BUMP in
      major | minor | patch | pending)
        if ! list_has "$published" "$basis"; then
          BUMP=pending-release
          NEXT=$CURRENT
        fi
        ;;
    esac
  fi
  require_version "$NEXT" "the derived next version (current=$CURRENT bump=$BUMP)"
  render_derivation "$format"
}

derive_eligible() {
  local count=$1 bump=$2 force=$3 format=$4 eligible
  [[ -n $count ]] || die 'eligible requires a commit count'
  [[ $count =~ ^[0-9]+$ ]] || die 'eligible commit count must be numeric'
  case $bump in
    major | minor | patch) ;;
    *) die 'eligible bump must be major, minor, or patch' ;;
  esac
  if [[ $force == true ]] || ((count >= MIN_RELEASE_COMMITS)); then
    eligible=true
  else
    eligible=false
  fi
  if [[ $format == json ]]; then
    printf '{"eligible":%s}\n' "$eligible"
  else
    printf '%s\n' "$eligible"
  fi
}

ROOT=$PWD
FORMAT=text
REFERENCE=HEAD
PUBLISHED=''
PUBLISHED_SET=false
FORCE=false
SUBCOMMAND=''
SUB_ARGS=()

while (($# > 0)); do
  case $1 in
    -h | --help | help) usage 0 ;;
    --root)
      (($# >= 2)) || die '--root requires a directory'
      ROOT=$2
      shift 2
      ;;
    --root=*)
      ROOT=${1#*=}
      shift
      ;;
    --ref)
      (($# >= 2)) || die '--ref requires a revision'
      REFERENCE=$2
      shift 2
      ;;
    --ref=*)
      REFERENCE=${1#*=}
      shift
      ;;
    --format)
      (($# >= 2)) || die '--format requires text or json'
      FORMAT=$2
      shift 2
      ;;
    --format=*)
      FORMAT=${1#*=}
      shift
      ;;
    --published)
      (($# >= 2)) || die '--published requires a tag list'
      PUBLISHED=$2
      PUBLISHED_SET=true
      shift 2
      ;;
    --published=*)
      PUBLISHED=${1#*=}
      PUBLISHED_SET=true
      shift
      ;;
    --force)
      FORCE=true
      shift
      ;;
    next | eligible | status)
      [[ -z $SUBCOMMAND ]] || die "one subcommand only, not '$SUBCOMMAND' and '$1'"
      SUBCOMMAND=$1
      shift
      ;;
    *)
      if [[ -z $SUBCOMMAND ]]; then
        die "unknown argument '$1' before a subcommand (see --help)"
      fi
      SUB_ARGS+=("$1")
      shift
      ;;
  esac
done

[[ -n $SUBCOMMAND ]] || usage 1
case $FORMAT in
  text | json) ;;
  *) die "--format must be text or json, not '$FORMAT'" ;;
esac
[[ -d $ROOT ]] || die "--root directory does not exist: $ROOT"

case $SUBCOMMAND in
  status | next)
    derive_next "$REFERENCE" "$PUBLISHED" "$PUBLISHED_SET" "$FORMAT"
    ;;
  eligible)
    ((${#SUB_ARGS[@]} >= 2)) ||
      die 'eligible requires a commit count and a bump: eligible <release-worthy> <bump>'
    ((${#SUB_ARGS[@]} <= 2)) || die 'eligible takes exactly two arguments'
    derive_eligible "${SUB_ARGS[0]}" "${SUB_ARGS[1]}" "$FORCE" "$FORMAT"
    ;;
esac
