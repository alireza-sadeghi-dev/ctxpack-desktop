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
ui/{app,overlays,parts,tree}.slint
src/lib.rs
src/source.rs        # where files come from: local fs or WSL
src/source/{local,ops,path}.rs
src/sort.rs          # Windows Explorer natural sort (StrCmpLogicalW + fallback)
src/workspace.rs     # several root folders, labels, merged rows
src/workspace/tree.rs
src/project.rs       # one root: ignore rules, tree, selection, filter
src/project/{rules,secrets,selection}.rs
src/pack.rs          # output text, token estimate
src/pack/text.rs
src/config.rs        # settings, recents, presets
src/gui.rs           # Slint <-> lib glue
src/gui/{actions,controls,drop,events,expansion,jobs,presets,save,state,wiring}.rs
src/gui/jobs/extra.rs
src/main.rs          # GUI bin "ctxpack", windows_subsystem = "windows" in release
src/bin/ctxpack-cli.rs
scripts/{dev-setup,release,ui-check}.sh
scripts/ui-check-{common,m3,m4}.sh
tests/{cli,config,core,icons,pack,paths,perf,secrets,security,source_wsl}.rs
```

## 4. Source (the most important part)
`Source` offers `list() -> [(rel_path, size)]`, `read([rel_path]) -> [(rel_path, bytes)]`, `git_changed() -> [rel_path]`.
Relative paths use `/`. Symlinks are skipped. Excluded directory names (setting; default `.git node_modules target .venv __pycache__`) are pruned during traversal.

- **Local**: std::fs.
- **Wsl** (used on Windows): never list or read through `\\wsl.localhost` (9P is very slow with many files). Run Linux tools inside the distro, prefixed by `wsl.exe -d <distro> --cd <root> --exec`:
  - list: `find . -type d ( -name A -o -name B ) -prune -o -type f -printf '%s\t%P\0'` (pass `(` `)` as separate args; no shell involved)
  - read: `tar -cf - --null -T -`, NUL-separated paths on stdin, stdout parsed with the `tar` crate. Write stdin from a separate thread, otherwise the pipes deadlock. On non-zero exit keep what arrived and report missing files.
- **git_changed** (both): run Git with `-c core.fsmonitor=false -c core.untrackedCache=false --no-optional-locks`, `--no-ext-diff --no-textconv`, `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL` to the null device, `GIT_ATTR_NOSYSTEM=1`, `GIT_TERMINAL_PROMPT=0`, and dangerous Git environment variables cleared (inside WSL via `env`); then `git diff --name-only --relative -z HEAD` plus `git ls-files -o --exclude-standard -z`, run at each root. No repo: a clear message. No HEAD yet: untracked only.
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
- Secret files are marked by path/name (`.env`, `.env.*` except `.env.example`, `.npmrc`, `.netrc`, `.git-credentials`, `.pgpass`, `.s3cfg`, `.htpasswd`, `.envrc`, `.pypirc`, `.dockercfg`, `credentials`, `credentials.json`, `.aws/credentials`, `.aws/config`, `.kube/config`, `.docker/config.json`, `.config/gcloud/application_default_credentials.json`, `service-account*.json`, `id_rsa*`, `id_ed25519*`, `id_ecdsa*`/`id_dsa*` except `*.pub`, `*.pem`, `*.key`, `*.pfx`, `*.p12`, `*.p8`, `*.jks`, `*.keystore`, `*.ppk`, `*.asc`, `*.gpg`, `*.kdbx`, `*.tfstate`, `*.tfvars`, `*.tfvars.json`) or by content (private-key headers, high-confidence token/password assignments, prefixed tokens, high-entropy tokens). Folder and bulk actions never select them; only an explicit tick on the file does. Content-secret files are redacted line-by-line when packed or previewed and reported as issues.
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

Token estimate = UTF-8 bytes / 4, shown with "≈". Scanning reads `.gitignore` files and, for content-secret detection, text candidates up to the max size (non-binary, non-secret by name); the tree still uses file sizes. Packing re-scans selected content, redacts possible secret lines, and reports each redaction/skip in issues; CLI prints issues to stderr.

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
`dirs::config_dir()/ctxpack/config.json`: settings (excluded dirs, max file KB, token budget; edited in the file, no settings screen), 10 recent folders, the current workspace (auto-saved, restored at startup) and named presets. A workspace is {roots: [{path, distro?, label, selection}], task, format}; loading a preset replaces the current one. Restored workspace and preset selections are revalidated after scanning: secret, ignored, missing or unselectable files are stripped from `selection.files` (and future refreshes re-sanitize if a root was temporarily unreadable). Write atomically. If the file is corrupt, rename it to `.bak` and start fresh.

## 9. CLI
```
ctxpack-cli distros
ctxpack-cli pack <path>... [--format md|xml] [-o FILE]
ctxpack-cli pack --preset NAME [--format md|xml] [-o FILE]
ctxpack-cli selftest-wsl [--distro NAME]
```
`pack` without a preset takes every text file that is not ignored and not secret; content-secret files are skipped with a warning naming them. `pack --preset` strips secret/ignored/missing selections and warns; explicitly selected content-secret files are redacted and reported. Parse arguments by hand.

## 10. Non-goals
Editing files, calling AI APIs, syntax highlighting, plugins, file watching (does not work over WSL), installer, auto-update, translations, tokenizer libraries, settings screen.

## 11. Decisions
- `default-run = "ctxpack"` so bare `cargo run -- ...` selects the GUI binary.
- `slint` is `~1.19` with feature `unstable-winit-030`; `slint-build` is a build dependency; core and GUI modules stay split into submodules to keep every file at most 350 lines.
- `serde` uses the `derive` feature explicitly; all SPEC dependencies are declared.
- Default token budget is 100,000.
- Selection stores covered folders plus explicit files; folder and bulk actions skip ignored/secret files, while secrets require an explicit tick; content-secret files are marked secret and redacted when packed or previewed.
- Git changed invokes Git with repository fsmonitor/untracked cache disabled, `--no-ext-diff --no-textconv`, isolated global/system config, and dangerous environment variables cleared (via `env` inside WSL).
- Secret detection covers common credential paths plus content patterns (private keys, prefixed/high-entropy tokens, sensitive key assignments); content-secret files are redacted and reported. Code-like false positives are ignored: inline `-----BEGIN` literals, short lowercase or dotted unquoted values, and high-entropy tokens inside URLs.
- Restored/preset selections are sanitized after scan; CLI `--preset` warns about stripped entries. The GUI auto-saved workspace keeps explicit secret file selections until restore sanitization strips them; presets save sanitized selections.
- Ignored files are excluded from All, Git changed, and folder tri-state/selection even when shown.
- `.opencode/opencode.jsonc` uses one explicit V2 `permissions` array (last matching rule wins) with hard denies for destructive shell/read/external actions, allowing safe git status/diff/ls-files, task git add/commit, and the cargo registry and `/tmp`; git deny rules are anchored to `git <subcommand> *` so commit messages containing subcommand words are allowed.
- `scripts/dev-setup.sh` verifies pinned rustup-init checksums and pins Rust 1.101.0; the `skills` CLI is pinned to 1.12.2, the skill source to commit `c2991ef3275c01ff92e74e44fecd623ec6aca621`, and the installed skill hash is verified.
- Tests cover fsmonitor hardening, secret path/content detection/redaction, restored selection sanitization, ignored bulk selection, OpenCode policy patterns, and setup pins.
- `pack::render` uses a two-space indented tree and escapes XML attributes but leaves file content raw.
- `build.rs` reports Slint compile errors with `eprintln!` + exit instead of `unwrap`/`expect`.
- CLI `pack` without `--preset` uses config settings, selects every non-ignored, non-secret, selectable text file, prints issues to stderr, and writes `-o` or stdout; `--format` overrides a preset's stored format.
- `selftest-wsl` defaults to the distro marked default by `wsl.exe -l -v`, builds and always removes both fixtures, and `Source::run_capture` carries command-prefix and Windows spawn flags.
- Windows CLI absolute POSIX paths (`/home/...`, `~/...`) use the default WSL distro; UNC paths work on both platforms.
- `Clear` replaces the workspace with an empty one, clears focus/UI state, increments generations and persists, keeping config recents and presets; recents store `Source::display_path()`.
- GUI folder adds use `Workspace::add_root_deferred`; scanning, preview reads, fresh packing, clipboard writes, config writes and native dialogs run on std threads and return via `upgrade_in_event_loop` with generation counters; config auto-save coalesces on a worker joined on exit.
- Copy packs freshly per request and clipboard drops stale generations; Save writes via `save_workspace_to` after `rfd` picks the path.
- `scripts/ui-check.sh` sources `scripts/ui-check-{common,m3,m4}.sh` to stay within 350 lines.
- Tree/selection paths stay linear: `Project::entry_selected` is used directly, folder tri-state uses one per-folder count pass, and `all_visible` updates selection sets directly.
- UI is always dark: `Palette.color-scheme = ColorScheme.dark`, winit `set_theme(Some(Theme::Dark))`, error text from `StyleMetrics.default-text-color` via `oklch`, and overlay scrims use `Palette.background` alpha.
- Explorer sorting lives in `src/sort.rs` with `StrCmpLogicalW` on Windows and natural case-insensitive fallback elsewhere; folders come first, roots keep added order.
- Tree expansion lives in `src/gui/expansion.rs`: roots start open with subfolders collapsed; arrow/double-click/Left/Right toggle only that folder, single click focuses only, checkbox changes selection only, F5 keeps expansion, filtering does not mutate expansion.
- Expand arrows and check marks use Slint `Path`, the mixed-state dash is a `Rectangle`, and `tests/icons.rs` rejects font-icon characters in `ui/*.slint` and `src/gui.rs`.
- Release binaries are published to GitHub Releases through `scripts/release.sh`; never commit `dist/`.

## 12. UI check (no display needed)
`scripts/ui-check.sh` creates two fixture folders, starts the app in the background with
`SLINT_EMIT_DEBUG_INFO=1 SLINT_MCP_PORT=8080 SLINT_BACKEND=headless cargo run -q --features slint/mcp -- <folder1> <folder2>`,
talks to `http://127.0.0.1:8080/mcp` with curl (initialize, tools/list, then the listed tools), and kills the app. Start, query and kill happen inside one script run. If the headless backend name has changed, check `i-slint-backend-testing` in the cargo registry.
Check the empty state, both root rows, removing one root, Explorer sort order, collapsed-by-default tree and one-level expansion, tri-state after clicking a folder, token total, filter. Take a screenshot, decode it to a PNG and look at it if your model accepts images; otherwise assert on the element tree.
Use a temporary config directory (`XDG_CONFIG_HOME`) in all tests.

## 13. Definition of done
- fmt, clippy (native, and `--target` of the Windows build) and tests pass.
- Release builds are produced for Linux and Windows; `dist/` is never committed.
- `selftest-wsl` prints PASS, including numeric sort order; `ctxpack.exe --smoke` (run from WSL) exits 0.
- UI check passes, including collapsed-by-default and one-level expansion; the icon-font character test passes.
