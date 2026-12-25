#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")/.."
source scripts/ui-check-common.sh

TMP="$(mktemp -d "${TMPDIR:-/tmp}/ctxpack-ui-check.XXXXXX")"
APP_PID=""
trap cleanup EXIT
mkdir -p "$TMP/alpha/src" "$TMP/beta/nested" "$TMP/config" "$TMP/smoke-config"
printf 'fn main() {}\n' > "$TMP/alpha/main.rs"
printf 'hello alpha\n' > "$TMP/alpha/readme.txt"
printf 'pub fn x() {}\n' > "$TMP/alpha/src/lib.rs"
printf 'SECRET=1\n' > "$TMP/alpha/.env"
printf 'notes beta\n' > "$TMP/beta/notes.txt"
printf 'deep beta\n' > "$TMP/beta/nested/deep.txt"
mkdir -p "$TMP/repo/ignored_dir"
printf '*.log\nignored_dir/\n' > "$TMP/repo/.gitignore"
printf 'old\n' > "$TMP/repo/changed.txt"
printf 'stable\n' > "$TMP/repo/stable.txt"
git -C "$TMP/repo" init -q
git -C "$TMP/repo" config user.email ui-check@example.com
git -C "$TMP/repo" config user.name ui-check
git -C "$TMP/repo" add .gitignore changed.txt stable.txt
git -C "$TMP/repo" -c commit.gpgsign=false commit -q -m init
printf 'changed\n' > "$TMP/repo/changed.txt"
printf 'new\n' > "$TMP/repo/fresh.txt"
printf 'SECRET=1\n' > "$TMP/repo/.env"
printf 'log\n' > "$TMP/repo/debug.log"
printf 'ignored\n' > "$TMP/repo/ignored_dir/ignored.txt"

export XDG_CONFIG_HOME="$TMP/config"
export SLINT_EMIT_DEBUG_INFO=1
export SLINT_MCP_PORT=8080
export SLINT_BACKEND=headless

cargo build -q --features slint/mcp --bin ctxpack

if ! env -u SLINT_MCP_PORT XDG_CONFIG_HOME="$TMP/smoke-config" SLINT_BACKEND=headless \
  timeout 15 target/debug/ctxpack --smoke >/dev/null 2>&1; then
  echo "FAIL: --smoke did not exit cleanly" >&2
  exit 1
fi
URL="http://127.0.0.1:${SLINT_MCP_PORT}/mcp"
INIT='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"ui-check","version":"1"}}}'
source scripts/ui-check-m3.sh
source scripts/ui-check-m4.sh
echo "PASS"
