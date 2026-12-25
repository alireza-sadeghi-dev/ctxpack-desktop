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
double_click_element() {
  call_tool click_element \
    "$(jq -cn --argjson h "$1" '{elementHandle:$h,action:"DoubleClick"}')" >/dev/null
}
set_value() {
  call_tool set_element_value \
    "$(jq -cn --argjson h "$1" --arg value "$2" '{elementHandle:$h,value:$value}')" >/dev/null
}
send_key_event() {
  call_tool dispatch_key_event \
    "$(jq -cn --argjson w "$WIN" --arg text "$1" --arg type "$2" \
      '{windowHandle:$w,text:$text,eventType:$type}')" >/dev/null
}
send_key() { send_key_event "$1" PressAndRelease; }
send_ctrl() {
  send_key_event $'\x11' Press
  send_key "$1"
  send_key_event $'\x11' Release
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
  row_exists main.rs && row_exists src && ! status_is "Scanning…"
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
element_absent() { ! handle_for "$1" "$2" >/dev/null 2>&1; }
scan_idle() { ! status_is "Scanning…"; }
filter_value_is() { [ "$(el_value "$(id_handle LeftToolbar::filter-edit)")" = "$1" ]; }
preset_is() { [ "$(el_value "$(id_handle AppWindow::preset-combo)")" = "$1" ]; }
