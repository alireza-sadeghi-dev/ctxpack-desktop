# Development

Development happens in WSL (Ubuntu/Debian). The Windows build is cross-compiled from there.

## First-time setup (or after a fresh clone)

```bash
git clone <repository-url> ctxpack && cd ctxpack
bash scripts/dev-setup.sh
```

## What is not in git, and how to get it back

| Item | What it is | How to restore |
|---|---|---|
| `.agents/` | AI agent skills (Slint) | `scripts/dev-setup.sh`, pinned by `skills-lock.json` |
| `target/` | build cache | `cargo build` |
| `dist/` | release binaries | GitHub Releases, or `scripts/release.sh` |
| `.idea/`, `.vscode/` | editor settings | recreated by the editor |

Skills only:

```bash
npx -y skills@1.12.2 install --frozen-lockfile -a opencode                                  # restore from skills-lock.json
npx -y skills@1.12.2 add https://github.com/slint-ui/ai-plugins/tree/c2991ef3275c01ff92e74e44fecd623ec6aca621 --skill slint -a opencode -y  # install again from scratch
npx -y skills@1.12.2 update                                                                # update, then commit skills-lock.json
```

## Daily commands

```bash
cargo run
cargo fmt --check && cargo clippy -q --all-targets -- -D warnings && cargo test -q
cargo clippy -q --target x86_64-pc-windows-gnu -- -D warnings
cargo build --target x86_64-pc-windows-gnu
bash scripts/ui-check.sh
./target/x86_64-pc-windows-gnu/debug/ctxpack-cli.exe selftest-wsl --distro "$WSL_DISTRO_NAME"
```

## Working with the AI agent (OpenCode v2)

`AGENTS.md` holds the rules, `SPEC.md` the specification.
Skills in `.agents/skills/` are discovered automatically. Run `opencode --auto`, use one session per task (`/new`):

```
Follow AGENTS.md: <task>.
Update SPEC.md, add tests, verify, commit, then stop.
```

## Release

1. Raise `version` in `Cargo.toml`, run `cargo build` (updates `Cargo.lock`), commit.
2. Run `bash scripts/release.sh`. It tests, builds both platforms and publishes a GitHub release.

The Linux binary may require a glibc at least as new as the one on the build machine.

## Known unverified
- Windows binaries have been run from WSL through interop (selftest and GUI smoke), not directly from native cmd/PowerShell/Explorer.
- Native appearance, dialogs, Explorer folder drops, and the Windows-only distro ComboBox/`parse_gui_path` behavior were not exercised; `platform_distros()` returns an empty list on Linux where GUI checks ran.
- The 20,000-file UI responsiveness was checked headlessly in debug; the release GUI was smoke-tested but not driven through MCP.
- `printenv HOME` resolution and `CREATE_NO_WINDOW`/`WSL_UTF8` behavior were not directly observed on Windows, though Windows `selftest-wsl` exercised `wsl.exe` distro listing and the WSL find/tar paths.
- Native Save/Add-folder dialogs and Ctrl+S/Ctrl+O shortcuts cannot be driven headlessly; `save_workspace_to` is unit-tested.
- Real Explorer folder drops are not exercised headlessly; the `DroppedFile` path compiles and is wired through `drop::install()`.
- The Windows dark title bar was compiled and smoke-tested but not inspected on a native Windows desktop; the dark Slint palette was verified from a headless screenshot.
- `StrCmpLogicalW` ordering was exercised by the Windows `selftest-wsl` binary from WSL, not on a native Windows desktop session.
