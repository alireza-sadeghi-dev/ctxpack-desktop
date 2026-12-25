STATUS: IN PROGRESS

- [x] **M0 skeleton**: crate, `.gitignore`, empty window, `scripts/ui-check.sh` working, and both builds proven (`cargo build` and `cargo build --target x86_64-pc-windows-gnu`).
- [x] **M1 core**: source, workspace, project, pack, config implemented with tests for gitignore, path parsing, Unicode/space names, secrets, tri-state/selection, label collisions, overlaps, failed roots, prefixes, fences and golden output.
- [x] **M2 CLI and real WSL proof**: Windows CLI built and `selftest-wsl --distro "$WSL_DISTRO_NAME"` printed PASS from WSL; CLI tests cover pack paths, XML, `-o`, presets and errors.
- [x] **M3 GUI core**
- [x] **M4 GUI rest**
- [ ] **M5 release**

## Decisions
- `default-run = "ctxpack"` so SPEC §12's bare `cargo run -- ...` selects the GUI binary.
- `slint` is `~1.19` with feature `unstable-winit-030`; `slint-build` is a build dependency.
- `serde` uses the `derive` feature explicitly (it was previously enabled only by host feature unification on native builds).
- Core modules are split into submodules (`source/{local,path}`, `project/rules`, `workspace/tree`, `pack/text`) to keep every file at most 350 lines.
- Default token budget is 100,000 (the spec does not specify a default).
- Selection stores covered folders plus explicit files; folder and bulk actions skip ignored/secret files, while secrets require an explicit tick.
- `pack::render` uses a two-space indented tree and escapes XML attributes but leaves file content raw.
- `build.rs` reports Slint compile errors with `eprintln!` + exit instead of `unwrap`/`expect`.
- All SPEC dependencies are declared from the start; unused-dependency warnings are expected until later milestones use them.
- Slint skill installed with `npx -y skills add slint-ui/ai-plugins --skill slint -a opencode -y` and read before writing `.slint`.
- CLI `pack` without `--preset` uses the config settings, selects every non-ignored, non-secret, selectable text file, prints issues to stderr, and writes `-o` or stdout. `--format` overrides a preset's stored format.
- `selftest-wsl` defaults to the default distro from `wsl.exe -l -v`, builds its WSL fixture via `wsl.exe ... sh -c`, builds its local fixture in the Windows temp dir, and always removes both; `Source::run_capture` carries the command-prefix and Windows spawn flags.
- Windows CLI absolute POSIX paths (`/home/...`, `~/...`) use the default WSL distro; UNC paths work on both platforms.
- GUI is split across `src/gui.rs`, `src/gui/{actions,controls,drop,events,jobs,presets,save,state,wiring}.rs`, `src/gui/jobs/extra.rs`, and `ui/{app,parts,overlays,tree}.slint`, keeping every file at most 350 lines; `src/source/ops.rs` keeps the source module under the limit.
- M4 adds filter/All/None, Show ignored, Git changed (per-root worker, skipping non-repo roots into the status line), recents (top overlay and empty state), preset save/load/delete via worker with generation guard, Clear, About with `AboutSlint`, keyboard shortcuts, and winit `DroppedFile` capture delivered to the UI thread through an `Arc<Mutex<Vec<String>>>` sink polled by a 100 ms Slint timer.
- `Clear` replaces the current workspace with an empty one, clears focus/UI state, increments generations, and persists, while keeping config recents and presets; recent entries store `Source::display_path()` (local path or `\\wsl.localhost\<distro>\<path>`).
- `scripts/ui-check.sh` sources `scripts/ui-check-{common,m3,m4}.sh` to stay within 350 lines; M4 checks cover filter, All/None, Show ignored, Git changed with skipped non-repo roots, arrow/Space/Delete/F5/Ctrl+F/Ctrl+Enter keys, About, recents, presets save/load/delete, Clear, empty-state recents/presets, config persistence, restart restore, and `--smoke`.
- GUI folder adds use `Workspace::add_root_deferred`; scanning, preview reads, fresh packing for Copy/Save, clipboard writes, config writes and native dialogs all run on std threads. Results return via `upgrade_in_event_loop` with generation counters for scans, previews, copies and saves.
- Copy packs freshly per request and the clipboard worker drops stale generations; Save writes via `save_workspace_to` after `rfd` picks the path. Config auto-saves on a coalescing worker thread that is joined on window exit.
- M3 delivered add/remove folders, collapsible tree, tri-state selection including explicit secrets, counts/token total, preview truncation/sanitization, format switch, Copy and Save; M4 adds the remaining GUI features listed above.
- `scripts/ui-check.sh` verifies M3+M4 headlessly through MCP: empty state, both roots, folder/file/root tri-state and counts, preview/task, Markdown/XML copy and clipboard (when `xclip` exists), PNG screenshot, root removal, add-by-path, overlap rejection, filter/All/None, Show ignored, Git changed, keyboard navigation/delete/refresh/copy shortcuts, About, recents, presets, Clear, config persistence and restart restore, plus `--smoke`.

## Unverified
- Windows binary is cross-compiled for `x86_64-pc-windows-gnu` and `cargo check` passes for that target, but it is not executed here.
- GUI was verified only headlessly on Linux through MCP and PNG header validation; native appearance, dialogs and Windows GUI paths were not exercised.
- WSL find/tar/git code is tested for real on Linux with an empty command prefix; `wsl.exe` invocation, distro listing, `printenv HOME` resolution and `CREATE_NO_WINDOW`/`WSL_UTF8` behavior were not run on Windows yet.
- The native Save/Add-folders dialogs and Ctrl+S/Ctrl+O shortcuts cannot be driven headlessly; `save_workspace_to` (fresh packing, error/issue paths) is unit-tested, but the button-to-dialog flows are not exercised by `scripts/ui-check.sh`.
- Real Explorer folder drops are not exercised headlessly; the `DroppedFile` handler through `slint::winit_030` is compiled and wired, while the headless backend runs through the same `drop::install()` call.
- The Windows-only distro ComboBox and `parse_gui_path` distro behavior compile for `x86_64-pc-windows-gnu` but were only run on Linux, where `platform_distros()` returns an empty list.
- Windows CLI was executed through WSL interop (`selftest-wsl` and `distros`), not from native Windows cmd/PowerShell; its `/home/...` default-distro path parsing was not exercised.
