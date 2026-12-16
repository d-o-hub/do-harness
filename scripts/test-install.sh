#!/usr/bin/env bash
# test-install.sh — end-to-end test for scripts/install.sh.
#
# Packages a locally built binary as a release artifact in a temp directory,
# serves it over file://, and asserts the installer verifies, extracts, and
# installs it. Also asserts a tampered artifact is rejected before install.
#
# Usage: scripts/test-install.sh [--bin PATH] [--version vX.Y.Z]
set -euo pipefail

# shellcheck disable=SC1091 # resolved at runtime from this script's directory
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/lib.sh"

ROOT="$(dh_repo_root)"
BIN="${ROOT}/target/release/do-harness"
VERSION=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --bin)
            BIN="${2:?--bin requires a value}"
            shift 2
            ;;
        --version)
            VERSION="${2:?--version requires a value}"
            shift 2
            ;;
        *)
            echo "test-install.sh: unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

[[ -x "$BIN" ]] || {
    echo "FAIL: binary not found or not executable: $BIN" >&2
    exit 1
}

if [[ -z "$VERSION" ]]; then
    VERSION="v$(dh_workspace_version "$ROOT")"
fi
[[ "$VERSION" == v* ]] || VERSION="v${VERSION}"

case "$(uname -s)/$(uname -m)" in
    Linux/x86_64) target="x86_64-unknown-linux-musl" ;;
    Linux/aarch64) target="aarch64-unknown-linux-musl" ;;
    Darwin/x86_64) target="x86_64-apple-darwin" ;;
    Darwin/arm64) target="aarch64-apple-darwin" ;;
    *)
        echo "SKIP: unsupported host platform $(uname -s)/$(uname -m)"
        exit 0
        ;;
esac

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

dist="$tmp/dist/$VERSION"
base="file://$tmp/dist"
name="do-harness-${VERSION}-${target}"
mkdir -p "$dist" "$tmp/pkg/$name"
cp "$BIN" "$tmp/pkg/$name/do-harness"
tar -czf "$dist/${name}.tar.gz" -C "$tmp/pkg" "$name"
# The digest comes from scripts/lib.sh's hashing-tool fallback. A missing tool
# yields an empty digest, which the installer rejects as a checksum mismatch.
printf '%s  %s\n' "$(dh_sha256_of "$dist/${name}.tar.gz")" "${name}.tar.gz" >"$dist/checksums.txt"

install_ok() {
    local bin_dir="$1" log="$2"
    bash "$ROOT/scripts/install.sh" --version "$VERSION" --base-url "$base" --bin-dir "$bin_dir" >"$log" 2>&1
}

# A `curl` shim that fails its first $2 calls, then delegates to the real one,
# so the installer's retry budget is exercised without the network. It records
# every call in a counter file the assertions below read.
make_flaky_curl() {
    local dir="$1" fails="$2" real
    real="$(command -v curl)"
    mkdir -p "$dir"
    cat >"$dir/curl" <<EOF
#!/bin/sh
state="${dir}/calls"
count=\$(cat "\$state" 2>/dev/null || echo 0)
count=\$((count + 1))
printf '%s' "\$count" >"\$state"
if [ "\$count" -le ${fails} ]; then
    echo "curl: (7) Failed to connect to the release origin: transient test failure" >&2
    exit 7
fi
exec "${real}" "\$@"
EOF
    chmod +x "$dir/curl"
}

# A transient download failure must recover inside the default budget: the
# advertised `curl | sh` one-liner has no wrapper to retry for the user.
flaky="$tmp/flaky"
make_flaky_curl "$flaky" 2
if ! PATH="$flaky:$PATH" DO_HARNESS_INSTALL_BACKOFF=0 \
    install_ok "$tmp/bin-retried" "$tmp/retried.log"; then
    cat "$tmp/retried.log" >&2
    echo "FAIL: installer gave up on a transient download failure" >&2
    exit 1
fi
[[ -x "$tmp/bin-retried/do-harness" ]] || {
    echo "FAIL: the retried install did not place an executable" >&2
    exit 1
}
grep -q "attempt 1/3 failed" "$tmp/retried.log" || {
    cat "$tmp/retried.log" >&2
    echo "FAIL: expected per-attempt retry diagnostics in the log" >&2
    exit 1
}

# The budget is bounded: a permanently failing origin must stop, not spin.
always="$tmp/always"
make_flaky_curl "$always" 999
if PATH="$always:$PATH" DO_HARNESS_INSTALL_ATTEMPTS=3 DO_HARNESS_INSTALL_BACKOFF=0 \
    install_ok "$tmp/bin-bounded" "$tmp/bounded.log"; then
    echo "FAIL: installer succeeded against an unreachable origin" >&2
    exit 1
fi
grep -q "download failed after 3 attempt(s)" "$tmp/bounded.log" || {
    cat "$tmp/bounded.log" >&2
    echo "FAIL: expected the bounded-budget diagnostic naming 3 attempts" >&2
    exit 1
}
[[ "$(cat "$always/calls")" -eq 3 ]] || {
    echo "FAIL: installer made $(cat "$always/calls") attempts, expected 3" >&2
    exit 1
}
[[ ! -e "$tmp/bin-bounded/do-harness" ]] || {
    echo "FAIL: a failed install placed a binary" >&2
    exit 1
}

# The checksum guard still fails closed while retries are enabled.
tampered_dist="$tmp/tampereddist"
mkdir -p "$tampered_dist/$VERSION"
cp "$dist/${name}.tar.gz" "$tampered_dist/$VERSION/${name}.tar.gz"
cp "$dist/checksums.txt" "$tampered_dist/$VERSION/checksums.txt"
printf 'tamper' >>"$tampered_dist/$VERSION/${name}.tar.gz"
if PATH="$flaky:$PATH" DO_HARNESS_INSTALL_BACKOFF=0 DO_HARNESS_INSTALL_ATTEMPTS=3 \
    bash "$ROOT/scripts/install.sh" --version "$VERSION" --base-url "file://$tampered_dist" \
    --bin-dir "$tmp/bin-retried-tampered" >"$tmp/retried-tamper.log" 2>&1; then
    echo "FAIL: retries accepted a tampered artifact" >&2
    exit 1
fi
grep -q "checksum mismatch" "$tmp/retried-tamper.log" || {
    cat "$tmp/retried-tamper.log" >&2
    echo "FAIL: expected a checksum mismatch while retries are enabled" >&2
    exit 1
}

if ! install_ok "$tmp/bin" "$tmp/install.log"; then
    cat "$tmp/install.log" >&2
    echo "FAIL: installer exited non-zero" >&2
    exit 1
fi
[[ -x "$tmp/bin/do-harness" ]] || {
    echo "FAIL: installer did not place an executable at $tmp/bin/do-harness" >&2
    exit 1
}
got="$("$tmp/bin/do-harness" version --format json | sed -n 's/.*"version": "\([^"]*\)".*/\1/p')"
[[ "v${got}" == "$VERSION" ]] || {
    echo "FAIL: installed version '${got}' does not match ${VERSION}" >&2
    exit 1
}

# Documented curl-pipeline contract: the README pipes the script into `sh`,
# which is dash on Debian/Ubuntu. Exercise that exact execution mode (script
# on stdin, arguments after -s --) to catch bashisms the file-mode run above
# cannot see.
pipe_ok() {
    local bin_dir="$1" log="$2"
    sh -s -- --version "$VERSION" --base-url "$base" --bin-dir "$bin_dir" <"$ROOT/scripts/install.sh" >"$log" 2>&1
}

if ! pipe_ok "$tmp/bin-piped" "$tmp/piped.log"; then
    cat "$tmp/piped.log" >&2
    echo "FAIL: piped (sh -s) installation exited non-zero" >&2
    exit 1
fi
[[ -x "$tmp/bin-piped/do-harness" ]] || {
    echo "FAIL: piped install did not place an executable at $tmp/bin-piped/do-harness" >&2
    exit 1
}

# Windows zip path (hermetic via DO_HARNESS_TARGET, so Linux CI covers it):
# stage a windows-msvc zip with do-harness.exe, verify install + tamper
# rejection. Skipped when zip/unzip tooling is unavailable.
win_target="x86_64-pc-windows-msvc"
win_name="do-harness-${VERSION}-${win_target}"
windist="$tmp/windist/$VERSION"
winbase="file://$tmp/windist"
mkdir -p "$windist" "$tmp/winpkg/$win_name"
cp "$BIN" "$tmp/winpkg/$win_name/do-harness.exe"
win_staged=0
if command -v zip >/dev/null 2>&1; then
    if (cd "$tmp/winpkg" && zip -qr "$windist/${win_name}.zip" "$win_name"); then
        win_staged=1
    fi
fi
if [[ "$win_staged" == "0" ]] && command -v python3 >/dev/null 2>&1; then
    if python3 - "$tmp/winpkg" "$windist/${win_name}.zip" "$win_name" <<'EOF'
import os
import sys
import zipfile
src, dest, top = sys.argv[1], sys.argv[2], sys.argv[3]
with zipfile.ZipFile(dest, "w", zipfile.ZIP_DEFLATED) as z:
    for root, _, files in os.walk(os.path.join(src, top)):
        for f in files:
            full = os.path.join(root, f)
            z.write(full, os.path.relpath(full, src))
EOF
    then
        win_staged=1
    fi
fi
if [[ "$win_staged" == "1" ]] && { command -v unzip >/dev/null 2>&1 || command -v 7z >/dev/null 2>&1; }; then
    printf '%s  %s\n' "$(dh_sha256_of "$windist/${win_name}.zip")" "${win_name}.zip" >"$windist/checksums.txt"
    if ! DO_HARNESS_TARGET="$win_target" bash "$ROOT/scripts/install.sh" --version "$VERSION" --base-url "$winbase" --bin-dir "$tmp/bin-win" >"$tmp/win-install.log" 2>&1; then
        cat "$tmp/win-install.log" >&2
        echo "FAIL: windows installer exited non-zero" >&2
        exit 1
    fi
    [[ -x "$tmp/bin-win/do-harness.exe" ]] || {
        echo "FAIL: windows installer did not place an executable at $tmp/bin-win/do-harness.exe" >&2
        exit 1
    }
    printf 'tamper' >>"$windist/${win_name}.zip"
    if DO_HARNESS_TARGET="$win_target" bash "$ROOT/scripts/install.sh" --version "$VERSION" --base-url "$winbase" --bin-dir "$tmp/bin-win-tampered" >"$tmp/win-tamper.log" 2>&1; then
        echo "FAIL: tampered windows artifact was accepted" >&2
        exit 1
    fi
    grep -q "checksum mismatch" "$tmp/win-tamper.log" || {
        cat "$tmp/win-tamper.log" >&2
        echo "FAIL: expected a checksum mismatch diagnostic for the windows zip" >&2
        exit 1
    }
else
    echo "SKIP: zip/python3 staging or unzip/7z extraction unavailable, skipping windows zip case"
fi

# Tampering with the artifact must fail checksum verification before install.
printf 'tamper' >>"$dist/${name}.tar.gz"
if install_ok "$tmp/bin-tampered" "$tmp/tamper.log"; then
    echo "FAIL: tampered artifact was accepted" >&2
    exit 1
fi
grep -q "checksum mismatch" "$tmp/tamper.log" || {
    cat "$tmp/tamper.log" >&2
    echo "FAIL: expected a checksum mismatch diagnostic" >&2
    exit 1
}
[[ ! -e "$tmp/bin-tampered/do-harness" ]] || {
    echo "FAIL: tampered artifact installed a binary" >&2
    exit 1
}

echo "test-install OK: verified, installed (bash file mode + sh pipeline mode + windows zip), recovered from a transient failure inside a bounded retry budget, and rejected a tampered artifact"
