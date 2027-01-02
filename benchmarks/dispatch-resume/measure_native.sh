#!/usr/bin/env bash
# Measures the native CLI opt-in arms against the Python simulation baseline.
# Run from the repository root after `cargo build -p do-harness`.
set -euo pipefail

CLI="${DO_HARNESS_BIN:-./target/debug/do-harness}"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

echo "=== Native CLI arm measurements ==="
echo

# Setup a minimal test repository
cd "$TMP"
git init -q
mkdir -p .agents/skills/demo plans src
cat > .agents/skills/demo/SKILL.md <<'EOF'
---
name: demo
description: A demo skill for measurement
---
Skill body content here for measurement purposes.
EOF
cat > plans/methods.json <<'EOF'
{"methods":[{"name":"mini","subtasks":[{"name":"design","sensor":null,"spike_candidate":false},{"name":"verify","sensor":"test","spike_candidate":false}],"preconditions":[]}]}
EOF
cat > do-harness.toml <<'EOF'
language='generic'
[[sensors]]
name='test'
argv=['true']
EOF
echo ".do-harness/" > .gitignore
echo "pub fn one() {}" > src/lib.rs
git add -A
git -c user.name=Test -c user.email=test@example.com commit -qm "initial"

"$OLDPWD/$CLI" task add "measure native arms" --method mini 2>/dev/null || \
    "$CLI" task add "measure native arms" --method mini

TASK_ID=1

echo "--- 1. Default context (no flags) ---"
DEFAULT_BYTES=$("$OLDPWD/$CLI" task context "$TASK_ID" --format json 2>/dev/null | wc -c) || \
    DEFAULT_BYTES=$("$CLI" task context "$TASK_ID" --format json | wc -c)
echo "bytes: $DEFAULT_BYTES"

echo
echo "--- 2. With --dispatch-check ---"
REV=$(git rev-parse HEAD)
DISPATCH_BYTES=$("$OLDPWD/$CLI" task context "$TASK_ID" --format json \
    --dispatch-check "$REV:$REV:src/lib.rs" 2>/dev/null | wc -c) || \
    DISPATCH_BYTES=$("$CLI" task context "$TASK_ID" --format json \
    --dispatch-check "$REV:$REV:src/lib.rs" | wc -c)
echo "bytes: $DISPATCH_BYTES (delta: $((DISPATCH_BYTES - DEFAULT_BYTES)))"

echo
echo "--- 3. With --prior-context ---"
INCR_BYTES=$("$OLDPWD/$CLI" task context "$TASK_ID" --format json \
    --prior-context "repo:1:tree:policy" 2>/dev/null | wc -c) || \
    INCR_BYTES=$("$CLI" task context "$TASK_ID" --format json \
    --prior-context "repo:1:tree:policy" | wc -c)
echo "bytes: $INCR_BYTES (delta: $((INCR_BYTES - DEFAULT_BYTES)))"

echo
echo "--- 4. With --advisory-file ---"
cat > advice.json <<'EOF'
{"scope":["do-harness","1","tree","policy"],"hint":"inspect release log"}
EOF
ADV_BYTES=$("$OLDPWD/$CLI" task context "$TASK_ID" --format json \
    --advisory-file advice.json 2>/dev/null | wc -c) || \
    ADV_BYTES=$("$CLI" task context "$TASK_ID" --format json \
    --advisory-file advice.json | wc -c)
echo "bytes: $ADV_BYTES (delta: $((ADV_BYTES - DEFAULT_BYTES)))"

echo
echo "--- 5. With --peer-summary ---"
cat > peers.json <<'EOF'
[{"summary":"sensor test failed on line 42","scope":["do-harness","1","tree","policy"],"detail_available":true}]
EOF
PEER_BYTES=$("$OLDPWD/$CLI" task context "$TASK_ID" --format json \
    --peer-summary peers.json 2>/dev/null | wc -c) || \
    PEER_BYTES=$("$CLI" task context "$TASK_ID" --format json \
    --peer-summary peers.json | wc -c)
echo "bytes: $PEER_BYTES (delta: $((PEER_BYTES - DEFAULT_BYTES)))"

echo
echo "--- 6. All flags combined ---"
ALL_BYTES=$("$OLDPWD/$CLI" task context "$TASK_ID" --format json \
    --dispatch-check "$REV:$REV:src/lib.rs" \
    --prior-context "repo:1:tree:policy" \
    --advisory-file advice.json \
    --peer-summary peers.json 2>/dev/null | wc -c) || \
    ALL_BYTES=$("$CLI" task context "$TASK_ID" --format json \
    --dispatch-check "$REV:$REV:src/lib.rs" \
    --prior-context "repo:1:tree:policy" \
    --advisory-file advice.json \
    --peer-summary peers.json | wc -c)
echo "bytes: $ALL_BYTES (delta: $((ALL_BYTES - DEFAULT_BYTES)))"

echo
echo "=== Summary ==="
echo "Default:    $DEFAULT_BYTES bytes"
echo "Dispatch:   $DISPATCH_BYTES bytes (+$((DISPATCH_BYTES - DEFAULT_BYTES)))"
echo "Incremental: $INCR_BYTES bytes (+$((INCR_BYTES - DEFAULT_BYTES)))"
echo "Advisory:   $ADV_BYTES bytes (+$((ADV_BYTES - DEFAULT_BYTES)))"
echo "Peer:       $PEER_BYTES bytes (+$((PEER_BYTES - DEFAULT_BYTES)))"
echo "All:        $ALL_BYTES bytes (+$((ALL_BYTES - DEFAULT_BYTES)))"
