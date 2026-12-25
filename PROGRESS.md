STATUS: DONE

- [x] **M0 skeleton**: crate, `.gitignore`, empty window, `scripts/ui-check.sh` working, and both builds proven (`cargo build` and `cargo build --target x86_64-pc-windows-gnu`).
- [x] **M1 core**: source, workspace, project, pack, config implemented with tests for gitignore, path parsing, Unicode/space names, secrets, tri-state/selection, label collisions, overlaps, failed roots, prefixes, fences and golden output.
- [x] **M2 CLI and real WSL proof**: Windows CLI built and `selftest-wsl --distro "$WSL_DISTRO_NAME"` printed PASS from WSL; CLI tests cover pack paths, XML, `-o`, presets and errors.
- [x] **M3 GUI core**
- [x] **M4 GUI rest**
- [x] **M5 release**: generated 20,000-file release test passes (list + tree ≈0.03 s total including selection); headless UI loads the 20k tree in ~0.7 s without freezing; release builds committed in `dist/linux/` and `dist/windows/`; clippy/tests pass natively and for `x86_64-pc-windows-gnu`; `selftest-wsl` prints PASS; Windows and Linux `--smoke` exit 0; README is 35 lines; full Definition of done verified.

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
- M5 removes the quadratic tree/selection paths: `Project::entry_selected` is used directly while matching files, folder tri-state comes from a single per-folder count pass, and `all_visible` updates selection sets directly.
- `tests/perf.rs` generates 20,000 files and asserts list + tree + select-all + tree stays under 3 s; release timing was ~30 ms total (tree ~11 ms) and debug headless UI rows were ready in ~0.7 s.
- Release artifacts are committed at `dist/linux/{ctxpack,ctxpack-cli}` and `dist/windows/{ctxpack.exe,ctxpack-cli.exe}`; objdump reports no MinGW runtime DLLs; `README.md` is 35 lines.
- M5 verification ran `dist/windows/ctxpack-cli.exe selftest-wsl` (explicit and default distro) from WSL, `dist/windows/ctxpack.exe --smoke` and `dist/linux/ctxpack --smoke` (exit 0), and the full `scripts/ui-check.sh` (PASS).
- Always-dark UI: `Palette.color-scheme = ColorScheme.dark` in `AppWindow` init, winit `set_theme(Some(Theme::Dark))` on the first window event, error text derived from `StyleMetrics.default-text-color` via `oklch`, and overlay scrims use `Palette.background` alpha instead of hard-coded light colors. Headless screenshot background sampled as `#1C1C1C`.
- Explorer sorting lives in `src/sort.rs`: Windows uses `StrCmpLogicalW` from `shlwapi` via plain FFI; the non-Windows fallback orders punctuation < digits < letters, compares numeric runs naturally, and is case-insensitive. Tree rows and packed tree/headings/XML use folders-first natural order; roots keep added order. `selftest-wsl` now asserts `file2.txt` before `file10.txt` and root added order.
- Tree expansion lives in `src/gui/expansion.rs`: roots start open with all subfolders collapsed; arrow click, double-click, and Left/Right toggle only that folder; single click focuses only; checkbox changes selection only; F5 keeps expansion; filtering shows matches without mutating expansion so clearing restores the previous state.
- Expand arrows and the check mark are drawn with Slint `Path`; the mixed-state dash is a `Rectangle`. `tests/icons.rs` fails if `ui/*.slint` or `src/gui.rs` contains characters in U+2190-21FF, U+2500-27BF, U+2B00-2BFF, or U+1F000 and above.
- Verification after these changes: fmt, clippy (native and `x86_64-pc-windows-gnu`), tests, release builds copied to `dist/`, objdump no MinGW runtime DLLs, `selftest-wsl` PASS (explicit and default distro), Windows and Linux `--smoke` exit 0, and full `scripts/ui-check.sh` PASS including collapsed-by-default, one-level expand, single-click focus, double-click expand/collapse, checkbox no-expand, filter/clear restore, and icon-font test.

## Unverified
- Windows binaries were run from WSL through interop (selftest and GUI smoke), not directly from native cmd/PowerShell/Explorer.
- Native appearance, dialogs, Explorer folder drops, and the Windows-only distro ComboBox/`parse_gui_path` behavior were not exercised; `platform_distros()` returns an empty list on Linux where GUI checks ran.
- The 20,000-file UI responsiveness was checked headlessly in debug; the release GUI was smoke-tested but not driven through MCP.
- `printenv HOME` resolution and `CREATE_NO_WINDOW`/`WSL_UTF8` behavior were not directly observed on Windows, though Windows `selftest-wsl` exercised `wsl.exe` distro listing and the WSL find/tar paths.
- Native Save/Add-folder dialogs and Ctrl+S/Ctrl+O shortcuts cannot be driven headlessly; `save_workspace_to` is unit-tested.
- Real Explorer folder drops are not exercised headlessly; the `DroppedFile` path through `slint::winit_030` compiles and is wired through `drop::install()`.
- The Windows dark title bar was compiled and smoke-tested but its visual appearance was not inspected on a native Windows desktop; the dark Slint palette was verified from a headless screenshot.
- `StrCmpLogicalW` ordering was exercised by the Windows `selftest-wsl` binary from WSL, but not on a native Windows desktop session.
