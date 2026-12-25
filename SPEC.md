# ctxpack — specification

## 1. Goal
The user picks files from one or more separate folders and gets one text (Markdown or XML) to paste into an AI chat.
Native desktop app. Primary target: Windows, opening projects that live inside WSL, about as fast as local ones. Secondary: Linux.
Build from scratch; this spec is the only source of truth. UI language is English (Slint has no RTL layout). File names and contents are UTF-8 and may be Persian.

## 2. Stack
- Rust stable, edition 2024, one package: a lib and two binaries.
- Slint `~1.19`, default winit backend and renderer, plus feature `unstable-winit-030` (folder drop). Enable `slint/mcp` only on the command line for UI checks, never in release builds.
- Dependencies, added with `cargo add`, no others: slint, slint-build, serde, serde_json, ignore, tar, rfd, arboard, anyhow, dirs. Dev: tempfile.

## 3. Layout
```
build.rs
ui/app.slint
src/lib.rs
src/source.rs        # where files come from: local fs or WSL
src/sort.rs          # Windows Explorer natural sort (StrCmpLogicalW + fallback)
src/workspace.rs     # several root folders, labels, merged rows
src/project.rs       # one root: ignore rules, tree, selection, filter
src/pack.rs          # output text, token estimate
src/config.rs        # settings, recents, presets
src/gui.rs           # Slint <-> lib glue
src/main.rs          # GUI bin "ctxpack", windows_subsystem = "windows" in release
src/bin/ctxpack-cli.rs
scripts/ui-check.sh
```

## 4. Source (the most important part)
`Source` offers `list() -> [(rel_path, size)]`, `read([rel_path]) -> [(rel_path, bytes)]`, `git_changed() -> [rel_path]`.
Relative paths use `/`. Symlinks are skipped. Excluded directory names (setting; default `.git node_modules target .venv __pycache__`) are pruned during traversal.

- **Local**: std::fs.
- **Wsl** (used on Windows): never list or read through `\\wsl.localhost` (9P is very slow with many files). Run Linux tools inside the distro, prefixed by `wsl.exe -d <distro> --cd <root> --exec`:
  - list: `find . -type d ( -name A -o -name B ) -prune -o -type f -printf '%s\t%P\0'` (pass `(` `)` as separate args; no shell involved)
  - read: `tar -cf - --null -T -`, NUL-separated paths on stdin, stdout parsed with the `tar` crate. Write stdin from a separate thread, otherwise the pipes deadlock. On non-zero exit keep what arrived and report missing files.
- **git_changed** (both): `git diff --name-only --relative -z HEAD` plus `git ls-files -o --exclude-standard -z`, run at each root. No repo: a clear message. No HEAD yet: untracked only.
- The command prefix is a field (`Vec<String>`), empty in tests, so the find/tar/git code is tested for real on Linux.
- Windows rules: spawn with CREATE_NO_WINDOW (0x08000000); set `WSL_UTF8=1`; list distros with `wsl.exe -l -v` (`*` marks the default); never canonicalize UNC paths.

Path input:
- `\\wsl.localhost\D\p`, `\\wsl$\D\p`, `\\?\UNC\wsl.localhost\D\p` (either slash, any case of the host) → Wsl(D, `/p`)
- on Windows, `/home/u/p` or `~/p` → Wsl(selected distro, p); resolve `~` with `printenv HOME`
- anything else → Local

## 5. Workspace and selection
- A workspace is an ordered list of root folders. Roots may mix Local and Wsl, and different distros. Each root has its own Source, ignore rules and selection; the rules below apply per root.
- Each root has a unique label: the folder name, else `<parent>-<name>`, else that plus `-2`, `-3`. The label is stored, so it does not change when other roots are removed.
- Adding a folder that equals, contains or lies inside an existing root (same local fs or same distro) is rejected with a message, so no file appears twice.
- Roots are scanned in parallel. A root that cannot be scanned shows its error on its row, keeps its stored selection and does not block the others.
- Apply root and nested `.gitignore` files with `ignore::gitignore`, identically for both sources. A "Show ignored" checkbox reveals ignored files.
- Binary files (by extension) and files over the max size (default 256 KB) are dimmed and not selectable.
- Secret files (`.env`, `.env.*` except `.env.example`, `*.pem`, `*.key`, `*.pfx`, `id_rsa*`, `id_ed25519*`) are marked. Folder and bulk actions never select them; only an explicit tick on the file does.
- Folders have tri-state checkboxes. A selection is stored as fully selected folders plus single files, so new files in a selected folder are included after refresh.
- Filter: case-insensitive substring of `label/rel_path`; space-separated terms are ANDed; matches are shown with their parents. "All" and "None" act on visible files.
- Tree and output order is Windows Explorer default name ascending: folders first, then files at every level, case-insensitive, natural numbers (`file2` before `file10`). On Windows use `StrCmpLogicalW` from `shlwapi` via plain FFI; the Linux Rust fallback orders punctuation < digits < letters. Roots keep their added order.

## 6. Output
Files are ordered by root (order added), then by the same Explorer natural order as the tree (folders first recursively, then files), so tree, headings and XML entries match. With one root, paths are relative to it; with two or more, every path (tree, headings, XML) is `label/rel_path`. Never output absolute paths.
Contents are read fresh at the moment of Copy or Save, one `read` call per root, roots in parallel. Files with NUL bytes or invalid UTF-8 are skipped. Anything skipped or unreadable, including a whole root, is named in the status line; never drop it silently.

Markdown (default):
````
# <root labels, comma separated>
## Tree
<fenced text tree of the selected files>
## Files
### <rel/path>
<fence><lang>
<content>
<fence>
## Task
<task text>
````
Fence length = max(3, longest backtick run in the content + 1). "Task" is omitted when empty and comes last, after the long context.

XML: `<project name="<labels>">`, `<tree>`, one `<file path="..">` per file with raw unescaped content, then `<task>`.

Token estimate = UTF-8 bytes / 4, shown with "≈". The tree uses file sizes, so scanning reads no contents (except `.gitignore`).

## 7. UI
One window, fluent std-widgets, always dark: set `Palette.color-scheme` to `ColorScheme.dark` at startup and ignore the system theme; make the Windows title bar dark via winit `set_theme(Some(Theme::Dark))`. Replace hard-coded light colors with Palette colors. Clean, dense, keyboard friendly.
- Top: distro ComboBox (Windows only), path field (Enter adds the folder), Add folders… (multi-select, `rfd` `pick_folders`), Recent (adds), Clear, Refresh.
- Left: filter, All, None, Git changed, Show ignored, then the tree.
- Right: read-only preview of the focused file (first 500 lines / 64 KB), task text box, preset ComboBox with Save and Delete (a preset is the whole workspace).
- Bottom: "N files · ≈T tokens" (red when over budget), format, Copy, Save…, status/error line, About (must contain Slint's `AboutSlint`; the free license requires attribution).
- Empty state: "Add a folder", recent folders and presets.
- Tree: Slint has no TreeView. Use a ListView over a flat VecModel of visible rows {depth, name, is_dir, expanded, check, tokens, flags}. Top-level rows are the roots: label, distro badge, tri-state box for the whole root, and a remove button (removes it from the workspace only, never from disk). Draw the tri-state box yourself with Slint shapes. Draw every icon (expand arrows, check mark, dash) with Slint `Path`/shapes, not font characters; a test fails if `ui/*.slint` or `src/gui.rs` contains characters in U+2190-21FF, U+2500-27BF, U+2B00-2BFF or U+1F000 and above. Toggling a checkbox updates rows in place (keep scroll position) and changes selection only, never expansion. Single click on a name only focuses; arrow click, double-click, or Left/Right expands/collapses only that folder, never recursively. A newly added or restored root shows only its direct children with all subfolders collapsed; re-expanding a folder or F5 keeps inner expanded state. Filtering may expand matches and clearing restores the previous expansion state. Give rows and controls accessible roles and labels.
- Git changed runs in every root; roots without a repository are skipped and named in the status line.
- Keys: ↑↓ move, ←→ collapse/expand, Space toggle, Ctrl+F filter, Ctrl+Enter copy, Ctrl+S save, Ctrl+O add folders, Delete remove the focused root, F5 refresh.
- Dropping folders from Explorer adds them (Windows; handle winit `DroppedFile` through `slint::winit_030`, because Slint's DropArea does not receive OS files).
- `ctxpack <path>...` starts a workspace with those folders; without arguments the last workspace is restored. `ctxpack --smoke` shows the window, quits after 2 s, exit code 0.
- All I/O and processes run on std threads; results return with `upgrade_in_event_loop`; a generation counter drops stale results. Show "Scanning…" while busy.

## 8. Config
`dirs::config_dir()/ctxpack/config.json`: settings (excluded dirs, max file KB, token budget; edited in the file, no settings screen), 10 recent folders, the current workspace (auto-saved, restored at startup) and named presets. A workspace is {roots: [{path, distro?, label, selection}], task, format}; loading a preset replaces the current one. Write atomically. If the file is corrupt, rename it to `.bak` and start fresh.

## 9. CLI
```
ctxpack-cli distros
ctxpack-cli pack <path>... [--format md|xml] [-o FILE]
ctxpack-cli pack --preset NAME [--format md|xml] [-o FILE]
ctxpack-cli selftest-wsl [--distro NAME]
```
`pack` without a preset takes every text file that is not ignored and not secret. Parse arguments by hand.

## 10. Non-goals
Editing files, calling AI APIs, syntax highlighting, plugins, file watching (does not work over WSL), installer, auto-update, translations, tokenizer libraries, settings screen.

## 11. Milestones (one per session)
Each ends with: `cargo fmt --check && cargo clippy -q --all-targets -- -D warnings && cargo test -q`, then update PROGRESS.md and `git commit`.

PROGRESS.md: line 1 is `STATUS: IN PROGRESS`, `STATUS: DONE` or `STATUS: BLOCKED <reason>`; then an M0–M5 checklist, then "Decisions" and "Unverified" (short bullets).

- [ ] **M0 skeleton**: crate, `.gitignore`, empty window, `scripts/ui-check.sh` working, and both builds proven: `cargo build` and `cargo build --target x86_64-pc-windows-gnu`. If gnu cannot link, use `cargo install --locked cargo-xwin` and target `x86_64-pc-windows-msvc`. If `npx` exists: `npx -y skills add slint-ui/ai-plugins --skill slint -a opencode -y`; read that SKILL.md before writing .slint (skip on failure).
- [ ] **M1 core**: source, workspace, project, pack, config, with tests: nested gitignore, path parsing, names with spaces and Persian letters, secrets, tri-state, persisted folder selection, label collisions, overlapping roots, failed root keeps its selection, path prefixes with one and two roots, Explorer natural sorting in tree and output, backtick fences, golden output.
- [ ] **M2 CLI and real WSL proof**: build the Windows CLI and run it from WSL: `<exe> selftest-wsl --distro "$WSL_DISTRO_NAME"`. It creates two temp roots with the same folder name, one inside the distro (Wsl) and one in the Windows temp dir (Local), both with `src/main.rs`. The Wsl one also has a file name with a space and Persian letters, numeric names (`file2`, `file10`), .gitignore, node_modules, .env, a binary file and a symlink. It packs both as one workspace, asserts the labels, exact file set, order and contents, removes them, prints PASS or FAIL.
- [ ] **M3 GUI core**: add and remove folders, tree with stopped-by-default subfolders and one-level expansion, selection, counts, preview, copy, save.
- [ ] **M4 GUI rest**: filter, keys, presets, recents, git changed, folder drop, About.
- [ ] **M5 release**: with a generated 20,000-file project, list + tree takes under 3 s in release and the UI never freezes; release builds in `dist/linux/` and `dist/windows/`; README of at most 40 lines; full Definition of done.

## 12. UI check (no display needed)
`scripts/ui-check.sh` creates two fixture folders, starts the app in the background with
`SLINT_EMIT_DEBUG_INFO=1 SLINT_MCP_PORT=8080 SLINT_BACKEND=headless cargo run -q --features slint/mcp -- <folder1> <folder2>`,
talks to `http://127.0.0.1:8080/mcp` with curl (initialize, tools/list, then the listed tools), and kills the app. Start, query and kill happen inside one script run. If the headless backend name has changed, check `i-slint-backend-testing` in the cargo registry.
Check the empty state, both root rows, removing one root, Explorer sort order, collapsed-by-default tree and one-level expansion, tri-state after clicking a folder, token total, filter. Take a screenshot, decode it to a PNG and look at it if your model accepts images; otherwise assert on the element tree.
Use a temporary config directory (`XDG_CONFIG_HOME`) in all tests.

## 13. Definition of done
- fmt, clippy (native, and `--target` of the Windows build) and tests pass.
- `dist/linux/ctxpack`, `dist/windows/ctxpack.exe` and `ctxpack-cli.exe` exist; `x86_64-w64-mingw32-objdump -p` shows no MinGW runtime DLL (gnu build).
- `selftest-wsl` prints PASS, including numeric sort order; `ctxpack.exe --smoke` (run from WSL) exits 0.
- UI check passes, including collapsed-by-default and one-level expansion; the icon-font character test passes.
- PROGRESS.md starts with `STATUS: DONE` and lists honestly anything not verified.
