#!/usr/bin/env bash
# Runs an exported build headless for a few frames and checks that the Rust
# extension loaded and the main scene showed the sim value.
# Usage: tools/smoke-export.sh <path-to-exported-binary>
set -euo pipefail

binary="$1"
expected="Main: spike value 5050"
log="$(mktemp)"

# --log-file works for the Windows GUI binary too, whose stdout is not captured.
"$binary" --headless --verbose --quit-after 30 --log-file "$log" >/dev/null 2>&1 || true

if grep -E "SCRIPT ERROR|ERROR:" "$log"; then
    echo "smoke-export: errors in output of $binary" >&2
    exit 1
fi
if ! grep -qF "$expected" "$log"; then
    echo "smoke-export: '$expected' not found; last output:" >&2
    tail -n 40 "$log" >&2
    exit 1
fi
echo "smoke-export: OK ($binary)"
