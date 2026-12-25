filter_edit=$(id_handle LeftToolbar::filter-edit)
set_value "$filter_edit" "main"
wait_for "filter main keeps main" row_exists main.rs
wait_for "filter main hides src" no_row src
wait_for "filter main hides beta root" no_row beta
wait_for "filter counts unchanged" counts_is "3 files · ≈9 tokens"
wait_for "filter value" filter_value_is "main"
set_value "$filter_edit" "SRC LIB"
wait_for "filter multi term" row_exists src/lib.rs
wait_for "filter hides main" no_row main.rs
wait_for "filter hides readme" no_row readme.txt
wait_for "filter keeps parent" row_exists src
invoke_default "$(handle_for Button None)"
wait_for "none filtered counts" counts_is "2 files · ≈6 tokens"
wait_for "src unchecked after none" checkbox_is src unchecked
invoke_default "$(handle_for Button All)"
wait_for "all filtered counts" counts_is "3 files · ≈9 tokens"
wait_for "src checked after all" checkbox_is src checked
set_value "$filter_edit" ""
wait_for "filter cleared rows" row_exists readme.txt
wait_for "filter clear restores collapsed" no_row src/lib.rs
invoke_default "$(handle_for Button None)"
wait_for "none counts" counts_is "0 files · ≈0 tokens"
wait_for "root unchecked after none" checkbox_is alpha unchecked
invoke_default "$(handle_for Button All)"
wait_for "all counts" counts_is "3 files · ≈9 tokens"
wait_for "root mixed after all" checkbox_is alpha mixed

invoke_default "$(handle_for ListItem alpha)"
send_key $'\uf701'
wait_for "arrow down src clears preview" preview_title_is "Preview"
send_key $'\uf701'
wait_for "arrow down env preview" preview_title_is ".env"
wait_for "env preview text" preview_value_is "SECRET=1"
send_key $'\uf701'
wait_for "arrow down main preview" preview_title_is "main.rs"
wait_for "main preview text" preview_value_is "fn main() {}"
send_key $'\x7f'
sleep 0.2
row_exists alpha
send_key $'\uf700'
wait_for "arrow up env preview" preview_title_is ".env"
invoke_default "$(handle_for ListItem src)"
wait_for "src focus clears preview" preview_title_is "Preview"
send_key $'\uf703'
wait_for "right expands src" row_exists src/lib.rs
send_key $'\uf702'
wait_for "left collapses src" no_row src/lib.rs
send_key $'\uf703'
wait_for "right re-expands src" row_exists src/lib.rs
send_key " "
wait_for "space deselect src" counts_is "2 files · ≈6 tokens"
send_key " "
wait_for "space select src" counts_is "3 files · ≈9 tokens"

printf 'extra\n' > "$TMP/alpha/extra.txt"
send_key $'\uf708'
wait_for "F5 adds file" row_exists extra.txt
wait_for "F5 scan idle" scan_idle
rm "$TMP/alpha/extra.txt"
send_key $'\uf708'
wait_for "F5 removes file" no_row extra.txt
wait_for "F5 second scan idle" scan_idle

invoke_default "$(handle_for ListItem alpha)"
send_ctrl "f"
sleep 0.1
send_key "r"
send_key "e"
send_key "a"
send_key "d"
wait_for "ctrl f focuses filter" filter_value_is "read"
wait_for "ctrl f hides main" no_row main.rs
wait_for "ctrl f keeps readme" row_exists readme.txt
set_value "$filter_edit" ""
wait_for "ctrl f cleanup" row_exists main.rs
send_ctrl $'\n'
wait_for "ctrl enter copy status" status_is "Copied 3 files to clipboard"
if command -v xclip >/dev/null 2>&1; then
  wait_for "ctrl enter clipboard" clipboard_contains '<file path="main.rs">'
fi

invoke_default "$(handle_for Button About)"
wait_for "about shows slint" handle_for Image '#MadeWithSlint'
invoke_default "$(handle_for Button 'Close about')"
wait_for "about closes" element_absent Image '#MadeWithSlint'

invoke_default "$(handle_for Button Recent)"
wait_for "recent overlay alpha" handle_for Button "$TMP/alpha"
wait_for "recent overlay beta" handle_for Button "$TMP/beta"
invoke_default "$(handle_for Button "$TMP/beta")"
wait_for "recent adds beta" row_exists beta
wait_for "recent added status" status_is "Added 1 folder(s)"
wait_for "recent beta first" config_ready ".recent[0] == \"$TMP/beta\""
wait_for "workspace has beta" config_ready '(.workspace.roots | length) == 2'

path_input=$(id_handle AppWindow::path-edit)
click_element "$path_input"
set_value "$path_input" "$TMP/repo"
send_key $'\n'
wait_for "repo added" row_exists repo
wait_for "repo scan" row_exists changed.txt
wait_for "repo added status" status_is "Added 1 folder(s)"
wait_for "repo fresh visible" row_exists fresh.txt
wait_for "ignored hidden log" no_row "debug.log (ignored)"
wait_for "ignored hidden dir" no_row ignored_dir
invoke_default "$(handle_for Checkbox 'Show ignored')"
wait_for "show ignored log" row_exists "debug.log (ignored)"
wait_for "show ignored dir" row_exists ignored_dir
wait_for "show ignored child collapsed" no_row "ignored_dir/ignored.txt (ignored)"
invoke_default "$(handle_for Button 'Expand ignored_dir')"
wait_for "show ignored child" row_exists "ignored_dir/ignored.txt (ignored)"
invoke_default "$(handle_for Checkbox 'Show ignored')"
wait_for "hide ignored log" no_row "debug.log (ignored)"
wait_for "hide ignored dir" no_row ignored_dir
invoke_default "$(handle_for Button 'Git changed')"
wait_for "git status" status_contains "Selected 2 changed file(s)"
wait_for "git skipped label" status_contains "skipped:"
wait_for "git skipped alpha" status_contains "alpha ("
wait_for "git skipped beta" status_contains "beta ("
wait_for "git counts" counts_is "5 files · ≈12 tokens"
wait_for "git changed checked" checkbox_is changed.txt checked
wait_for "git fresh checked" checkbox_is fresh.txt checked
wait_for "git stable unchecked" checkbox_is stable.txt unchecked
invoke_default "$(handle_for Button 'Remove repo')"
wait_for "repo removed" no_row repo
wait_for "counts after repo remove" counts_is "3 files · ≈9 tokens"

invoke_default "$(handle_for Button 'Save preset')"
wait_for "preset dialog" handle_for TextInput "Preset name"
set_value "$(handle_for TextInput "Preset name")" "both"
invoke_default "$(handle_for Button 'Confirm preset save')"
wait_for "preset saved both" status_is "Saved preset both"
wait_for "preset both config" config_ready \
  '(.presets.both.roots | length) == 2 and .presets.both.task == "Explain this code" and .presets.both.format == "xml"'
wait_for "preset combo both" preset_is "both"

invoke_default "$(handle_for Button 'Remove beta')"
wait_for "beta removed" no_row beta
set_value "$(id_handle AppWindow::task-edit)" "Base task"
wait_for "base task" task_is "Base task"
invoke_default "$(handle_for Button 'Save preset')"
wait_for "preset dialog second" handle_for TextInput "Preset name"
set_value "$(handle_for TextInput "Preset name")" "alpha-only"
invoke_default "$(handle_for Button 'Confirm preset save')"
wait_for "preset saved alpha-only" status_is "Saved preset alpha-only"
wait_for "preset alpha-only config" config_ready \
  '(.presets["alpha-only"].roots | length) == 1 and .presets["alpha-only"].task == "Base task"'
wait_for "preset combo alpha-only" preset_is "alpha-only"

invoke_action "$(id_handle AppWindow::preset-combo)" Expand
sleep 0.2
send_key $'\uf701'
sleep 0.2
send_key $'\n'
wait_for "preset both loaded" status_contains "Loaded preset both"
wait_for "preset restores beta" row_exists beta
wait_for "preset restores task" task_is "Explain this code"
wait_for "preset both counts" counts_is "3 files · ≈9 tokens"
wait_for "preset both workspace" config_ready \
  '(.workspace.roots | length) == 2 and .workspace.task == "Explain this code"'

invoke_action "$(id_handle AppWindow::preset-combo)" Expand
sleep 0.2
send_key $'\uf700'
sleep 0.2
send_key $'\n'
wait_for "preset alpha-only loaded" status_contains "Loaded preset alpha-only"
wait_for "preset removes beta" no_row beta
wait_for "preset base task" task_is "Base task"
wait_for "preset alpha-only counts" counts_is "3 files · ≈9 tokens"
wait_for "preset alpha-only workspace" config_ready \
  '(.workspace.roots | length) == 1 and .workspace.task == "Base task"'

invoke_default "$(handle_for Button 'Delete preset')"
wait_for "preset deleted" status_is "Deleted preset alpha-only"
wait_for "preset delete config" config_ready \
  '.presets["alpha-only"] == null and (.presets.both.roots | length) == 2'

invoke_default "$(handle_for Button Clear)"
wait_for "clear empty state" id_exists AppWindow::empty-title
wait_for "clear rows" no_rows
wait_for "clear counts" counts_is "0 files · ≈0 tokens"
wait_for "clear persisted" config_ready '(.workspace.roots | length) == 0'
wait_for "empty preset button" handle_for Button "Preset both"
wait_for "empty recent alpha" handle_for Button "$TMP/alpha"
wait_for "recents kept" config_ready ".recent | index(\"$TMP/alpha\") != null"
invoke_default "$(handle_for Button "Preset both")"
wait_for "empty preset loads both" row_exists beta
wait_for "empty preset task" task_is "Explain this code"
wait_for "empty preset counts" counts_is "3 files · ≈9 tokens"
wait_for "empty preset workspace" config_ready '(.workspace.roots | length) == 2'

invoke_default "$(handle_for Button Clear)"
wait_for "clear again" id_exists AppWindow::empty-title
invoke_default "$(handle_for Button "$TMP/alpha")"
wait_for "recent adds alpha" row_exists alpha
wait_for "alpha fresh counts" counts_is "0 files · ≈0 tokens"
wait_for "recent alpha first" config_ready ".recent[0] == \"$TMP/alpha\""

invoke_default "$(handle_for ListItem alpha)"
send_key $'\x7f'
wait_for "delete key removes root" id_exists AppWindow::empty-title
wait_for "delete key no rows" no_rows
wait_for "delete persisted" config_ready '(.workspace.roots | length) == 0'

invoke_default "$(handle_for Button "Preset both")"
wait_for "preset reload for restart" row_exists beta
wait_for "restart preset task" task_is "Explain this code"
wait_for "restart preset counts" counts_is "3 files · ≈9 tokens"

stop_app
sleep 0.5
start_app
wait_for "m4 restart rows" scan_ready
wait_for "m4 restart beta" row_exists beta
wait_for "m4 restart task" task_is "Explain this code"
wait_for "m4 restart format" format_is "XML"
wait_for "m4 restart counts" counts_is "3 files · ≈9 tokens"
wait_for "m4 restart preset config" config_ready \
  '(.presets.both.roots | length) == 2 and (.recent | length) >= 1'
