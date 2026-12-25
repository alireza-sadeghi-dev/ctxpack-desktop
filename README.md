# ctxpack

Native desktop app for picking files from local or WSL folders and packing them into one
Markdown or XML block to paste into an AI chat. Built with Rust and Slint; targets Windows
(including projects inside WSL) and Linux.

## Download
Prebuilt Windows and Linux binaries are on the [GitHub Releases](https://github.com/alireza-sadeghi-dev/ctxpack-desktop/releases) page.

## Features
- Multiple roots (local and per-distro WSL), nested `.gitignore`, binary/secret/large markers.
- Tree with tri-state folder selection, filter, All/None, Git changed, Show ignored.
- Read-only file preview (64 KB / 500 lines), task text, Markdown/XML output, token estimate.
- Presets, recent folders, auto-saved workspace/config, clipboard Copy, Save.
- Keyboard shortcuts: arrows, Space, Delete, F5, Ctrl+F, Ctrl+O, Ctrl+S, Ctrl+Enter.
- Folder drop from Explorer on Windows (winit).

## Build and run
```sh
cargo run -- /path/to/folder      # GUI; later starts restore the last workspace
cargo build --release            # release binaries in target/release
cargo test
scripts/ui-check.sh              # headless Slint MCP UI check
```
Windows cross-build: `cargo build --release --target x86_64-pc-windows-gnu`.

## CLI
```sh
ctxpack-cli distros
ctxpack-cli pack <path>... [--format md|xml] [-o FILE]
ctxpack-cli pack --preset NAME [--format md|xml] [-o FILE]
ctxpack-cli selftest-wsl [--distro NAME]
```

## Config
`dirs::config_dir()/ctxpack/config.json` stores settings (excluded dirs, max file KB, token
budget), recent folders, the current workspace and named presets. Corrupt configs are moved
to `config.json.bak` and replaced with defaults.

Development guide: [DEVELOPMENT.md](DEVELOPMENT.md)
