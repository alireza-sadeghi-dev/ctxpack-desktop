#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")/.."

TMP="$(mktemp -d "${TMPDIR:-/tmp}/ctxpack-ui-check.XXXXXX")"
APP_PID=""
cleanup() {
  if [ -n "$APP_PID" ]; then
    pkill -TERM -P "$APP_PID" 2>/dev/null || true
    kill "$APP_PID" 2>/dev/null || true
    wait "$APP_PID" 2>/dev/null || true
  fi
  rm -rf "$TMP"
}
trap cleanup EXIT

mkdir -p "$TMP/alpha" "$TMP/beta" "$TMP/config"
printf 'fn main() {}\n' > "$TMP/alpha/main.rs"
printf 'hello\n' > "$TMP/beta/notes.txt"

export XDG_CONFIG_HOME="$TMP/config"
export SLINT_EMIT_DEBUG_INFO=1
export SLINT_MCP_PORT=8080
export SLINT_BACKEND=headless

cargo build -q --features slint/mcp --bin ctxpack

cargo run -q --features slint/mcp -- "$TMP/alpha" "$TMP/beta" >"$TMP/app.log" 2>&1 &
APP_PID=$!

URL="http://127.0.0.1:${SLINT_MCP_PORT}/mcp"
INIT='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"ui-check","version":"1"}}}'

mcp() {
  curl -fsS -m 10 -X POST "$URL" \
    -H "Content-Type: application/json" \
    -H "Accept: application/json, text/event-stream" \
    -d "$1"
}

call_tool() {
  local name=$1 args=$2 id=$3 payload
  payload=$(jq -cn --arg name "$name" --argjson args "$args" --argjson id "$id" \
    '{jsonrpc:"2.0",id:$id,method:"tools/call",params:{name:$name,arguments:$args}}')
  mcp "$payload"
}

init=""
for _ in $(seq 1 240); do
  init=$(mcp "$INIT" 2>/dev/null || true)
  [ -n "$init" ] && break
  if ! kill -0 "$APP_PID" 2>/dev/null && [ -z "$(pgrep -P "$APP_PID" 2>/dev/null || true)" ]; then
    echo "app exited before MCP server started" >&2
    cat "$TMP/app.log" >&2
    exit 1
  fi
  sleep 0.5
done
if [ -z "$init" ]; then
  echo "MCP server did not start" >&2
  cat "$TMP/app.log" >&2
  exit 1
fi
echo "$init" | jq -e '.result.capabilities' >/dev/null

mcp '{"jsonrpc":"2.0","method":"notifications/initialized"}' >/dev/null || true

tools_list=$(mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}')
echo "$tools_list" | jq -e '.result.tools | length >= 10' >/dev/null
echo "$tools_list" | jq -e '[.result.tools[].name] | index("take_screenshot") != null' >/dev/null

win_json=$(call_tool list_windows '{}' 3)
handle=$(echo "$win_json" | jq -r '.result.content[0].text | fromjson | .windowHandles[0]')
[ "$handle" != "null" ]

win_args=$(jq -cn --argjson h "$handle" '{windowHandle:$h}')
props=$(call_tool get_window_properties "$win_args" 4)
root_handle=$(echo "$props" | jq -r '.result.content[0].text | fromjson | .rootElementHandle')
[ "$root_handle" != "null" ]

tree_args=$(jq -cn --argjson h "$root_handle" '{elementHandle:$h,maxElements:200}')
tree=$(call_tool get_element_tree "$tree_args" 5)
echo "$tree" | jq -r '.result.content[0].text' | jq -e '.elements | length > 0' >/dev/null

shot=$(call_tool take_screenshot "$win_args" 6)
echo "$shot" | jq -r '.result.content[] | select(.type == "image") | .data' | base64 -d > "$TMP/screenshot.png"
png_magic=$(od -An -tx1 -N4 "$TMP/screenshot.png" | tr -d ' \n')
[ "$png_magic" = "89504e47" ]

if [ -n "${UI_CHECK_SCREENSHOT:-}" ]; then
  cp "$TMP/screenshot.png" "$UI_CHECK_SCREENSHOT"
fi

echo "PASS"
