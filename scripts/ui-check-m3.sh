start_app "$TMP/alpha" "$TMP/beta"

tools_list=$(mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}')
echo "$tools_list" | jq -e '.result.tools | length >= 10' >/dev/null
echo "$tools_list" | jq -e '[.result.tools[].name] | index("take_screenshot") != null' >/dev/null
refresh_tree
jq -e '.elements | length > 0' >/dev/null <<<"$TREE"

wait_for "initial scan" scan_ready
for label in alpha beta ".env (secret)" main.rs readme.txt src notes.txt nested; do
  row_exists "$label"
done
wait_for "collapsed src child hidden" no_row src/lib.rs
wait_for "collapsed nested child hidden" no_row nested/deep.txt
click_element "$(handle_for ListItem src)"
wait_for "single click src focuses only" no_row src/lib.rs
wait_for "single click src preview" preview_title_is "Preview"
double_click_element "$(handle_for ListItem nested)"
wait_for "double click expands nested" row_exists nested/deep.txt
double_click_element "$(handle_for ListItem nested)"
wait_for "double click collapses nested" no_row nested/deep.txt
invoke_default "$(handle_for Button 'Expand nested')"
wait_for "one level expand shows child" row_exists nested/deep.txt
invoke_default "$(handle_for Button 'Collapse nested')"
wait_for "collapse hides child" no_row nested/deep.txt
wait_for "initial counts" counts_is "0 files · ≈0 tokens"
wait_for "initial preview" preview_title_is "Preview"
expect_eq "initial preview text" "$(el_value "$(id_handle AppWindow::preview-text-edit)")" ""
expect_eq "initial task" "$(el_value "$(id_handle AppWindow::task-edit)")" ""
wait_for "initial format" format_is "Markdown"
expect_eq "copy enabled" "$(el_enabled "$(id_handle AppWindow::copy-button)")" "true"
expect_eq "save enabled" "$(el_enabled "$(id_handle AppWindow::save-button)")" "true"

invoke_default "$(handle_for Checkbox 'Select src')"
wait_for "folder selection counts" counts_is "1 files · ≈3 tokens"
wait_for "checkbox does not expand" no_row src/lib.rs
wait_for "folder checked" checkbox_is src checked
invoke_default "$(handle_for Button 'Expand src')"
wait_for "expanded src shows child" row_exists src/lib.rs
wait_for "folder child checked" checkbox_is "src/lib.rs" checked
wait_for "folder parent mixed" checkbox_is alpha mixed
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
for label in alpha ".env (secret)" main.rs readme.txt src; do
  row_exists "$label"
done
wait_for "restored collapsed src" no_row src/lib.rs
wait_for "restored counts" counts_is "3 files · ≈9 tokens"
wait_for "restored mixed check" checkbox_is alpha mixed
wait_for "restored secret unchecked" checkbox_is ".env (secret)" unchecked
wait_for "restored task" task_is "Explain this code"
wait_for "restored format" format_is "XML"
wait_for "restored preview" preview_title_is "Preview"

