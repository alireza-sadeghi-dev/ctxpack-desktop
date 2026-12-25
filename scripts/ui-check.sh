#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")/.."

TMP="$(mktemp -d "${TMPDIR:-/tmp}/ctxpack-ui-check.XXXXXX")"
APP_PID=""
stop_app() {
  if [ -n "$APP_PID" ]; then
    pkill -TERM -P "$APP_PID" 2>/dev/null || true
    kill "$APP_PID" 2>/dev/null || true
    wait "$APP_PID" 2>/dev/null || true
    APP_PID=""
  fi
}
cleanup() {
  stop_app
  rm -rf "$TMP"
}
trap cleanup EXIT

mkdir -p "$TMP/alpha/src" "$TMP/beta" "$TMP/config" "$TMP/smoke-config"
printf 'fn main() {}\n' > "$TMP/alpha/main.rs"
printf 'hello alpha\n' > "$TMP/alpha/readme.txt"
printf 'pub fn x() {}\n' > "$TMP/alpha/src/lib.rs"
printf 'SECRET=1\n' > "$TMP/alpha/.env"
printf 'notes beta\n' > "$TMP/beta/notes.txt"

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
mcp() {
  curl -fsS -m 10 -X POST "$URL" \
    -H "Content-Type: application/json" \
    -H "Accept: application/json, text/event-stream" \
    -d "$1"
}
call_tool() {
  local name=$1 args=$2 payload response
  payload=$(jq -cn --arg name "$name" --argjson args "$args" --argjson id "$RANDOM" \
    '{jsonrpc:"2.0",id:$id,method:"tools/call",params:{name:$name,arguments:$args}}')
  response=$(mcp "$payload")
  if ! jq -e '.result' >/dev/null 2>&1 <<<"$response"; then
    echo "MCP call $name failed: $response" >&2
    return 1
  fi
  printf '%s\n' "$response"
}
call_json() {
  call_tool "$1" "$2" | jq -er '.result.content[0].text'
}
start_app() {
  cargo run -q --features slint/mcp -- "$@" >>"$TMP/app.log" 2>&1 &
  APP_PID=$!
  local init=""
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
  jq -e '.result.capabilities' >/dev/null <<<"$init"
  mcp '{"jsonrpc":"2.0","method":"notifications/initialized"}' >/dev/null || true
  WIN=$(call_json list_windows '{}' | jq -c '.windowHandles[0]')
  [ "$WIN" != "null" ]
  local props
  props=$(call_json get_window_properties "{\"windowHandle\":$WIN}")
  ROOT=$(jq -c '.rootElementHandle' <<<"$props")
  [ "$ROOT" != "null" ]
}
refresh_tree() {
  TREE=$(call_json get_element_tree "$(jq -cn --argjson h "$ROOT" '{elementHandle:$h,maxElements:1000}')")
}
handle_for() {
  refresh_tree
  local handle
  handle=$(jq -c --arg role "$1" --arg label "$2" \
    '[.elements[] | select(.accessibleRole == $role and .accessibleLabel == $label) | .handle][0] // empty' <<<"$TREE")
  if [ -z "$handle" ]; then
    echo "missing element: $1 [$2]" >&2
    return 1
  fi
  printf '%s\n' "$handle"
}
id_handle() {
  call_json find_elements_by_id \
    "$(jq -cn --argjson w "$WIN" --arg id "$1" '{windowHandle:$w,elementsId:$id}')" |
    jq -ec '.elementHandles[0]'
}
id_exists() {
  id_handle "$1" >/dev/null 2>&1
}
el_json() {
  call_json get_element_properties "$(jq -cn --argjson h "$1" '{elementHandle:$h}')"
}
el_label() { el_json "$1" | jq -r '.accessibleLabel // ""'; }
el_value() { el_json "$1" | jq -r '.accessibleValue // ""'; }
el_enabled() { el_json "$1" | jq -r '.accessibleEnabled == true'; }
invoke_action() {
  call_tool invoke_accessibility_action \
    "$(jq -cn --argjson h "$1" --arg action "$2" '{elementHandle:$h,action:$action}')" >/dev/null
}
invoke_default() { invoke_action "$1" Default_; }
click_element() {
  call_tool click_element "$(jq -cn --argjson h "$1" '{elementHandle:$h}')" >/dev/null
}
set_value() {
  call_tool set_element_value \
    "$(jq -cn --argjson h "$1" --arg value "$2" '{elementHandle:$h,value:$value}')" >/dev/null
}
send_key() {
  call_tool dispatch_key_event \
    "$(jq -cn --argjson w "$WIN" --arg text "$1" \
      '{windowHandle:$w,text:$text,eventType:"PressAndRelease"}')" >/dev/null
}
wait_for() {
  local desc=$1
  shift
  for _ in $(seq 1 120); do
    if "$@" >/dev/null 2>&1; then
      return 0
    fi
    sleep 0.1
  done
  echo "FAIL: timed out waiting for $desc" >&2
  if [ -n "${ROOT:-}" ]; then
    refresh_tree || true
    jq -r '.elements[] | select(.accessibleRole or .accessibleLabel) |
      [(.accessibleRole // ""), (.accessibleLabel // ""), (.accessibleValue // "")] | @tsv' \
      <<<"$TREE" >&2 || true
  fi
  exit 1
}
expect_eq() {
  local desc=$1 actual=$2 expected=$3
  if [ "$actual" != "$expected" ]; then
    echo "FAIL: $desc: expected [$expected], got [$actual]" >&2
    exit 1
  fi
}
row_exists() {
  refresh_tree
  jq -e --arg label "$1" \
    '.elements[] | select(.accessibleRole == "ListItem" and .accessibleLabel == $label)' \
    >/dev/null <<<"$TREE"
}
no_rows() {
  refresh_tree
  jq -e '[.elements[] | select(.accessibleRole == "ListItem")] | length == 0' >/dev/null <<<"$TREE"
}
no_row() {
  refresh_tree
  jq -e --arg label "$1" \
    '[.elements[] | select(.accessibleRole == "ListItem" and .accessibleLabel == $label)] | length == 0' \
    >/dev/null <<<"$TREE"
}
counts_is() { [ "$(el_label "$(id_handle AppWindow::counts-text)")" = "$1" ]; }
status_is() { [ "$(el_label "$(id_handle AppWindow::status-text)")" = "$1" ]; }
status_contains() {
  case "$(el_label "$(id_handle AppWindow::status-text)")" in
    *"$1"*) return 0 ;;
    *) return 1 ;;
  esac
}
preview_title_is() { [ "$(el_label "$(id_handle AppWindow::preview-title-text)")" = "$1" ]; }
preview_value_is() { [ "$(el_value "$(id_handle AppWindow::preview-text-edit)")" = "$1" ]; }
task_is() { [ "$(el_value "$(id_handle AppWindow::task-edit)")" = "$1" ]; }
format_is() { [ "$(el_value "$(id_handle AppWindow::format-combo)")" = "$1" ]; }
checkbox_is() {
  local handle
  handle=$(handle_for Checkbox "Select $1") || return 1
  [ "$(el_value "$handle")" = "$2" ]
}
scan_ready() {
  row_exists main.rs && row_exists notes.txt && ! status_is "Scanning…"
}
scan_ready_alpha() {
  row_exists main.rs && row_exists src/lib.rs && ! status_is "Scanning…"
}
config_ready() {
  [ -f "$TMP/config/ctxpack/config.json" ] &&
    jq -e "$1" "$TMP/config/ctxpack/config.json" >/dev/null 2>&1
}
clipboard_contains() {
  case "$(timeout 5 xclip -o -selection clipboard 2>/dev/null)" in
    *"$1"*) return 0 ;;
    *) return 1 ;;
  esac
}

start_app "$TMP/alpha" "$TMP/beta"

tools_list=$(mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}')
echo "$tools_list" | jq -e '.result.tools | length >= 10' >/dev/null
echo "$tools_list" | jq -e '[.result.tools[].name] | index("take_screenshot") != null' >/dev/null
refresh_tree
jq -e '.elements | length > 0' >/dev/null <<<"$TREE"

wait_for "initial scan" scan_ready
for label in alpha beta ".env (secret)" main.rs readme.txt src src/lib.rs notes.txt; do
  row_exists "$label"
done
wait_for "initial counts" counts_is "0 files · ≈0 tokens"
wait_for "initial preview" preview_title_is "Preview"
expect_eq "initial preview text" "$(el_value "$(id_handle AppWindow::preview-text-edit)")" ""
expect_eq "initial task" "$(el_value "$(id_handle AppWindow::task-edit)")" ""
wait_for "initial format" format_is "Markdown"
expect_eq "copy enabled" "$(el_enabled "$(id_handle AppWindow::copy-button)")" "true"
expect_eq "save enabled" "$(el_enabled "$(id_handle AppWindow::save-button)")" "true"

invoke_default "$(handle_for Checkbox 'Select src')"
wait_for "folder selection counts" counts_is "1 files · ≈3 tokens"
wait_for "folder child checked" checkbox_is "src/lib.rs" checked
wait_for "folder parent mixed" checkbox_is alpha mixed
wait_for "folder checked" checkbox_is src checked
invoke_default "$(handle_for Checkbox 'Select src')"
wait_for "folder deselected counts" counts_is "0 files · ≈0 tokens"
wait_for "root unchecked after folder" checkbox_is alpha unchecked

invoke_default "$(handle_for Checkbox 'Select alpha')"
wait_for "alpha selection counts" counts_is "3 files · ≈9 tokens"
for name in "alpha mixed" ".env (secret) unchecked" "main.rs checked" "readme.txt checked" \
  "src checked" "src/lib.rs checked" "beta unchecked" "notes.txt unchecked"; do
  checkbox_is "${name% *}" "${name##* }" || {
    echo "FAIL: checkbox $name" >&2
    exit 1
  }
done

invoke_default "$(handle_for ListItem 'main.rs')"
wait_for "preview title" preview_title_is "alpha/main.rs"
wait_for "preview text" preview_value_is "fn main() {}"

set_value "$(id_handle AppWindow::task-edit)" "Explain this code"
wait_for "task value" task_is "Explain this code"

invoke_default "$(id_handle AppWindow::copy-button)"
wait_for "copy status" status_is "Copied 3 files to clipboard"
if command -v xclip >/dev/null 2>&1; then
  wait_for "clipboard markdown" clipboard_contains "### alpha/main.rs"
  clipboard_contains "# alpha, beta"
  clipboard_contains "Explain this code"
  if clipboard_contains ".env"; then
    echo "FAIL: unselected secret appeared in clipboard" >&2
    exit 1
  fi
fi

invoke_default "$(handle_for Checkbox 'Select .env (secret)')"
wait_for "all alpha selected counts" counts_is "4 files · ≈12 tokens"
wait_for "alpha checked" checkbox_is alpha checked
wait_for "secret checked" checkbox_is ".env (secret)" checked

invoke_action "$(id_handle AppWindow::format-combo)" Expand
sleep 0.2
send_key $'\uf701'
sleep 0.2
send_key $'\n'
wait_for "format switch" format_is "XML"

invoke_default "$(id_handle AppWindow::copy-button)"
wait_for "xml copy status" status_is "Copied 4 files to clipboard"
if command -v xclip >/dev/null 2>&1; then
  wait_for "clipboard xml" clipboard_contains '<project name="alpha, beta">'
  clipboard_contains '<file path="alpha/.env">'
  clipboard_contains "<task>"
fi

shot=$(call_tool take_screenshot "$(jq -cn --argjson w "$WIN" '{windowHandle:$w}')")
echo "$shot" | jq -r '.result.content[] | select(.type == "image") | .data' | base64 -d > "$TMP/screenshot.png"
expect_eq "screenshot png" "$(od -An -tx1 -N4 "$TMP/screenshot.png" | tr -d ' \n')" "89504e47"
if [ -n "${UI_CHECK_SCREENSHOT:-}" ]; then
  cp "$TMP/screenshot.png" "$UI_CHECK_SCREENSHOT"
fi

invoke_default "$(handle_for Button 'Remove beta')"
wait_for "beta row removed" no_row beta
[ -d "$TMP/beta" ]
wait_for "focus title after remove" preview_title_is "main.rs"
wait_for "preview survives remove" preview_value_is "fn main() {}"
wait_for "counts survive remove" counts_is "4 files · ≈12 tokens"
wait_for "config after remove beta" config_ready \
  '(.workspace.roots | length) == 1 and .workspace.roots[0].label == "alpha" and .workspace.roots[0].selection.folders == [""] and .workspace.roots[0].selection.files == [".env"] and .workspace.task == "Explain this code" and .workspace.format == "xml"'

invoke_default "$(handle_for Button 'Remove alpha')"
wait_for "empty state" id_exists AppWindow::empty-title
wait_for "no rows" no_rows
wait_for "empty counts" counts_is "0 files · ≈0 tokens"
wait_for "preview cleared" preview_title_is "Preview"
wait_for "preview text cleared" preview_value_is ""
expect_eq "copy disabled" "$(el_enabled "$(id_handle AppWindow::copy-button)")" "false"
expect_eq "save disabled" "$(el_enabled "$(id_handle AppWindow::save-button)")" "false"
[ -d "$TMP/alpha" ]
wait_for "config after removing all roots" config_ready '(.workspace.roots | length) == 0'

path_input=$(id_handle AppWindow::path-edit)
click_element "$path_input"
set_value "$path_input" "$TMP/alpha"
send_key $'\n'
wait_for "alpha added by path" row_exists alpha
wait_for "rescanned alpha" scan_ready_alpha
wait_for "added status" status_is "Added 1 folder(s)"
wait_for "fresh alpha counts" counts_is "0 files · ≈0 tokens"

invoke_default "$(handle_for Checkbox 'Select alpha')"
wait_for "added alpha selection" counts_is "3 files · ≈9 tokens"
wait_for "task kept" task_is "Explain this code"
wait_for "format kept" format_is "XML"

click_element "$path_input"
set_value "$path_input" "$TMP/alpha"
send_key $'\n'
wait_for "overlap error" status_contains "overlaps existing root"
wait_for "config after re-add" config_ready \
  '(.workspace.roots | length) == 1 and .workspace.roots[0].label == "alpha" and .workspace.roots[0].selection.folders == [""] and .workspace.roots[0].selection.files == [] and .workspace.task == "Explain this code" and .workspace.format == "xml"'

stop_app
sleep 0.5
start_app
wait_for "restored rows" scan_ready_alpha
wait_for "restored beta absent" no_row beta
for label in alpha ".env (secret)" main.rs readme.txt src src/lib.rs; do
  row_exists "$label"
done
wait_for "restored counts" counts_is "3 files · ≈9 tokens"
wait_for "restored mixed check" checkbox_is alpha mixed
wait_for "restored secret unchecked" checkbox_is ".env (secret)" unchecked
wait_for "restored task" task_is "Explain this code"
wait_for "restored format" format_is "XML"
wait_for "restored preview" preview_title_is "Preview"

echo "PASS"
