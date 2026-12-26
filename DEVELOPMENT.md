# Development

User-facing features, shortcuts, CLI usage, config and troubleshooting are in [README.md](README.md). The specification is [SPEC.md](SPEC.md).

## Setup

Development happens in WSL (Ubuntu/Debian). The Windows build is cross-compiled from there.

1. Clone the repository and enter it:

```bash
git clone https://github.com/alireza-sadeghi-dev/ctxpack-desktop.git ctxpack
cd ctxpack
```

2. Run the setup script. It is safe to run again and uses sudo for missing apt packages:

```bash
bash scripts/dev-setup.sh
```

The script installs missing packages (`build-essential`, `pkg-config`, `git`, `curl`, `jq`, `ripgrep`, `libfontconfig-dev`, `libxkbcommon-dev`, `libxkbcommon-x11-0`, `libwayland-dev`, `libgtk-3-dev`, `mingw-w64`, `gh`), installs pinned rustup-init 1.29.4 (when rustup is missing) after checking its SHA-256, installs Rust 1.101.0 (minimal profile) with `rustfmt`, `clippy`, and the `x86_64-pc-windows-gnu` target, then restores the Slint skill and verifies its hash. It prints a warning if Node.js (`npx`) is missing and a note if OpenCode v2 is missing. Node.js is needed for skills; `gh` for releases.

## Restore skills only

`skills-lock.json` pins the Slint skill. `.agents/` is ignored by git, so restore it after a fresh clone or if it is missing:

```bash
npx -y skills@1.12.2 install --frozen-lockfile -a opencode
```

If `skills-lock.json` is missing, install the pinned skill from scratch and commit the lock file:

```bash
npx -y skills@1.12.2 add https://github.com/slint-ui/ai-plugins/tree/c2991ef3275c01ff92e74e44fecd623ec6aca621 --skill slint -a opencode -y
```

Pinned tools: skills 1.12.2, Slint skill commit `c2991ef3275c01ff92e74e44fecd623ec6aca621`.

## Daily commands

```bash
cargo run -- --smoke                     # GUI smoke test: shows window, exits after 2 s
XDG_CONFIG_HOME="$(mktemp -d)" SLINT_BACKEND=headless cargo run -q --features slint/mcp -- --smoke
cargo run --bin ctxpack-cli -- pack <path>...
cargo fmt --check
cargo clippy -q --all-targets -- -D warnings
cargo test -q
cargo clippy -q --target x86_64-pc-windows-gnu -- -D warnings
cargo build --target x86_64-pc-windows-gnu
bash scripts/ui-check.sh
UI_CHECK_SCREENSHOT="$PWD/docs/screenshot.png" bash scripts/ui-check.sh
./target/x86_64-pc-windows-gnu/debug/ctxpack-cli.exe selftest-wsl --distro "$WSL_DISTRO_NAME"
```

`scripts/ui-check.sh` starts the app headlessly with a temporary config directory and checks it over Slint's MCP interface. The `selftest-wsl` command needs WSL and is normally run from WSL with the Windows cross-built binary.

## Data flow

`ui/*.slint` connects to `src/gui.rs` and `src/gui/*`. GUI actions call `Workspace` and `Project` (`src/workspace*.rs`, `src/project*.rs`), which read folders through `Source` (`src/source*.rs`: local filesystem or `wsl.exe` running `find`, `tar`, and `git`). `src/pack*.rs` renders selected files as Markdown or XML for the clipboard or a file; `src/config.rs` stores JSON atomically; `src/sort.rs` provides Explorer natural order. Scanning, preview, packing, dialogs, clipboard writes, and config writes run on std threads and return through `upgrade_in_event_loop` with generation counters. `src/main.rs` starts the GUI; `src/bin/ctxpack-cli.rs` is the CLI.

## To change X, edit Y

| Change | Edit |
|---|---|
| Window, layout, labels, shortcuts, overlays | `ui/app.slint`, `ui/parts.slint`, `ui/tree.slint`, `ui/overlays.slint` |
| GUI wiring, state, actions, jobs, expansion, drop, presets, save | `src/gui.rs`, `src/gui/*.rs` |
| Local/WSL listing, reading, git changed, path parsing, Windows flags | `src/source.rs`, `src/source/{local,ops,path}.rs` |
| Ignore rules, binary and secret detection, selection, redaction | `src/project.rs`, `src/project/{rules,secrets,selection}.rs` |
| Roots, labels, filter, tree rows, persist/revalidate workspace | `src/workspace.rs`, `src/workspace/tree.rs` |
| Output format, tree text, fences, token estimate | `src/pack.rs`, `src/pack/text.rs` |
| Explorer natural sort | `src/sort.rs` |
| Settings, config path, recents, presets | `src/config.rs` |
| CLI commands and flags | `src/bin/ctxpack-cli.rs` |
| Slint build | `build.rs`, `Cargo.toml` |
| Setup, UI check, release scripts | `scripts/dev-setup.sh`, `scripts/ui-check*.sh`, `scripts/release.sh` |
| Tests | `tests/` and unit tests in `src/` |
| User docs, spec, agent rules | `README.md`, `README.fa.md`, `SPEC.md`, `AGENTS.md` |
| OpenCode permissions | `.opencode/opencode.jsonc` |

## Tests and checks

Run all tests with `cargo test -q`. Run one integration test with `cargo test --test <file> <test_name>`, for example `cargo test --test secrets content_secrets_are_marked_and_redacted`.

| Test or check | Covers |
|---|---|
| `tests/cli.rs` | CLI `pack` selections, Markdown/XML, `-o`, presets, content-secret warnings, bad arguments |
| `tests/config.rs` | Defaults, atomic save/load roundtrip, corrupt config to `.bak`, recent cap |
| `tests/core.rs` | Nested `.gitignore`, tri-state, folder selection, labels, overlap, failed root, filter, Explorer order |
| `tests/icons.rs` | No icon-font characters in `ui/*.slint` or `src/gui.rs` |
| `tests/pack.rs` | Golden Markdown/XML, one/multi-root paths, ordering, fences, fresh reads, skipped issues |
| `tests/paths.rs` | WSL UNC paths, local/Windows POSIX paths, `~` expansion |
| `tests/perf.rs` | 20,000-file list, tree and select within 3 seconds |
| `tests/secrets.rs` | Secret paths/content, redaction, false positives, ignored bulk actions, restored sanitization |
| `tests/security.rs` | OpenCode permission rules, git bypass blocking, setup and docs pins, release archives |
| `tests/source_wsl.rs` | Local/WSL list with spaces and Persian names, pruning, tar read/missing, git hardening and changed files |
| Unit tests in `src/` | Sorting, expansion, preview limits and errors, fresh save writes and write errors |
| `cargo fmt --check` | Formatting |
| `cargo clippy -q --all-targets -- -D warnings` | Lints for Linux and tests |
| `cargo clippy -q --target x86_64-pc-windows-gnu -- -D warnings` | Lints for Windows target |
| `bash scripts/ui-check.sh` | Headless Slint MCP checks, fixture behavior, `--smoke`, optional screenshot |
| `selftest-wsl` | WSL and local fixtures, labels, numeric sort, Markdown pack, cleanup; prints `PASS` |

## Release

1. Raise `version` in `Cargo.toml`, run `cargo build` so `Cargo.lock` updates, run `cargo test -q`, and commit with a clean working tree.
2. Log in once with `gh auth login`.
3. Run `bash scripts/release.sh`. It checks `gh`, the clean tree, the version, and that the release does not exist; runs `cargo test -q --locked`; builds Linux and `x86_64-pc-windows-gnu` release binaries; runs Windows `selftest-wsl` when `WSL_DISTRO_NAME` is set; writes `dist/release/ctxpack-v<version>-{windows-x86_64.zip,linux-x86_64.tar.gz}` (each including `LICENSE`) and `SHA256SUMS`; then runs `git push` and `gh release create`. Never commit `dist/`.

The Linux binary may require a glibc at least as new as the build machine's.

## Working with OpenCode

OpenCode v2 reads `AGENTS.md` every session and discovers skills in `.agents/skills/`. `.opencode/opencode.jsonc` uses one explicit V2 permissions array (last matching rule wins): hard denies for destructive shell actions, dangerous Git commands, external directories, and secret file reads; allows safe `git status`/`diff`/`ls-files`, task `git add`/`commit`, the cargo registry, and `/tmp`. `tests/security.rs` checks this policy. Use one task per session (`/new`), run `opencode --auto`, and prompt like:

```
Follow AGENTS.md: <task>.
Update SPEC.md, add tests, verify, commit, then stop.
```

## Known unverified items

- Windows binaries have been run from WSL through interop (selftest and GUI smoke), not directly from native cmd/PowerShell/Explorer.
- Native appearance, dialogs, Explorer folder drops, and the Windows-only distro ComboBox/`parse_gui_path` behavior were not exercised; `platform_distros()` returns an empty list on Linux where GUI checks ran.
- The 20,000-file UI responsiveness was checked headlessly in debug; the release GUI was smoke-tested but not driven through MCP.
- `printenv HOME` resolution and `CREATE_NO_WINDOW`/`WSL_UTF8` behavior were not directly observed on Windows, though Windows `selftest-wsl` exercised `wsl.exe` distro listing and the WSL find/tar paths.
- Native Save/Add-folder dialogs and Ctrl+S/Ctrl+O shortcuts cannot be driven headlessly; `save_workspace_to` is unit-tested.
- Real Explorer folder drops are not exercised headlessly; the `DroppedFile` path compiles and is wired through `drop::install()`.
- The Windows dark title bar was compiled and smoke-tested but not inspected on a native Windows desktop; the dark Slint palette was verified from a headless screenshot.
- `StrCmpLogicalW` ordering was exercised by the Windows `selftest-wsl` binary from WSL, not on a native Windows desktop session.
