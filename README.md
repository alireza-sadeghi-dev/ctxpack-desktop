# ctxpack

<p align="center"><a href="README.fa.md">راهنمای این برنامه را به زبان فارسی بخوانید</a></p>

<p align="center"><img src="docs/notice-en.svg" width="720" alt="This project was built entirely with AI, with minimal human involvement. Use it at your own risk."></p>

ctxpack is a desktop app for Windows and Linux. It picks files from one or more local or WSL folders and packs them into one Markdown or XML text to paste into an AI chat. Use it when you need to send a chosen set of project files to an AI service without uploading a whole folder.

![ctxpack window](docs/screenshot.png)

## Download and run

Prebuilt binaries are on [GitHub Releases](https://github.com/alireza-sadeghi-dev/ctxpack-desktop/releases). Each release contains `ctxpack-v<version>-windows-x86_64.zip` (`ctxpack.exe`, `ctxpack-cli.exe`, `LICENSE`), `ctxpack-v<version>-linux-x86_64.tar.gz` (`ctxpack`, `ctxpack-cli`, `LICENSE`), and `SHA256SUMS`.

Requirements: Windows x86_64 (WSL installed with a Linux distro for WSL folders), or Linux x86_64 with a graphical desktop. The Linux binary may require a recent glibc version.

The binaries are not code-signed. Verify the archive checksum in `SHA256SUMS` or [build from source](DEVELOPMENT.md) if you prefer.

### Windows

1. Download `ctxpack-v<version>-windows-x86_64.zip` from [GitHub Releases](https://github.com/alireza-sadeghi-dev/ctxpack-desktop/releases).
2. Extract the zip.
3. Double-click `ctxpack.exe`. If Windows SmartScreen warns, click **More info** > **Run anyway**.

### Linux

```
tar -xzf ctxpack-v<version>-linux-x86_64.tar.gz
./ctxpack <path>...
```

Without arguments the last workspace is restored. Passing folders starts a workspace with those folders.

## Quick start: WSL folder to pasted result

1. Start `ctxpack.exe` on Windows (or `./ctxpack` on Linux).
2. On Windows, choose the distro in the top-left distro box. The default distro is selected at startup.
3. Add a WSL folder: type `/home/<user>/<project>` or `~/<project>` in the path box and press Enter, or type `\\wsl.localhost\<Distro>\home\<user>\<project>`. You can also click `Add folders…`, use `Recent`, or drop a folder from Explorer on Windows.
4. Expand folders and tick files or folders. A folder tick selects its selectable files, but not secret, ignored, binary, or too-large files. New files in a ticked folder are included after `Refresh`.
5. Optional: narrow with `Filter`, select changed files with `Git changed`, reveal ignored files with `Show ignored`, and type a `Task`.
6. Choose `Markdown` or `XML` in the format box.
7. Click `Copy` or press Ctrl+Enter, then paste the result into your AI chat. `Save…` or Ctrl+S writes it to a file. Check the output before pasting it into an AI service.

## Features

- Several root folders, local or WSL, even from different distros. Labels come from folder names. Adding a folder that overlaps an existing root is rejected.
- WSL folders are listed and read inside the distro, not through `\\wsl.localhost`.
- Nested `.gitignore` rules; `Show ignored` reveals ignored files, dimmed. Binary files and files larger than 256 KB by default are dimmed and cannot be selected.
- Tri-state folder checkboxes; `All` and `None` act on visible files. `Filter` matches case-insensitive substrings of the folder name and path, with space-separated terms combined with AND. `Git changed` selects changed and untracked files in each Git root; roots without a repository are skipped and named in the status line.
- Read-only preview of the focused file (first 500 lines or 64 KB), with content-secret lines redacted. Click a file name to focus and preview it; click a folder arrow or double-click a folder name to expand or collapse only that folder.
- Markdown or XML output with a tree, file entries, code fences that handle backticks in files, and an optional task. Token estimate is shown with `≈` and turns red over the budget (100,000 by default).
- Presets (workspace, task, format), up to 10 recent folders, and an auto-saved current workspace. `Clear` empties the workspace but keeps recents and presets.
- Folder `Remove` buttons remove the root from the workspace only, never from disk. `Refresh` rescans and keeps selection. Drop folders from Explorer on Windows.

## Secret files

- Secret files show a `secret` flag by path or name (for example `.env`, `.npmrc`, `.aws/credentials`, `*.pem`, `id_rsa*`) or by content (private keys, token or password assignments, prefixed or high-entropy tokens).
- Folder ticks, `All`, `Git changed`, and other bulk actions never select secret or ignored files. Only ticking the file itself selects it.
- Content-secret files are marked `secret`; in preview and output, matching lines become `[REDACTED: possible secret]` (preview adds `[possible secret content redacted]` at the top). Copy and Save list redacted or skipped files in the status line. Path-secret files are not redacted unless their content also matches a content pattern.
- Restored workspaces and presets strip secret, ignored, missing, or unselectable selections. CLI `pack` skips content-secret files and names them.

## Shortcuts

| Key | Action |
|---|---|
| Up / Down | Move focus |
| Left / Right | Collapse or expand the focused folder |
| Space | Toggle selection of the focused row |
| Delete | Remove the focused root from the workspace |
| F5 | Refresh all roots |
| Ctrl+F | Focus the filter |
| Ctrl+Enter | Copy packed text |
| Ctrl+S | Save to a file |
| Ctrl+O | Open `Add folders…` |
| Enter in path box | Add the typed folder |

## CLI examples

Use `ctxpack-cli.exe` on Windows and `ctxpack-cli` on Linux.

```
ctxpack-cli --help
ctxpack-cli distros
ctxpack-cli pack <path>...
ctxpack-cli pack <path>... --format xml -o <output>.xml
ctxpack-cli pack --preset <name> --format md -o <output>.md
ctxpack-cli selftest-wsl --distro <distro>
```

`distros` lists WSL distros (`*` marks the default). `pack` without `--preset` selects all selectable, non-ignored, non-secret text files and writes to stdout or `-o`. `--format` accepts `md` or `xml`. `--preset` uses saved selection, task, and format; `--format` overrides the stored format. Secret, ignored, missing, or unselectable selections are stripped with a warning, and content-secret files are reported as skipped. Issues go to stderr. `selftest-wsl` checks WSL access, uses the default distro when `--distro` is omitted, and prints `PASS` or `FAIL`.

## Config file

The config file is `ctxpack/config.json` in the user config folder: `$XDG_CONFIG_HOME/ctxpack/config.json` (or `~/.config/ctxpack/config.json`) on Linux, and `%APPDATA%\ctxpack\config.json` on Windows.

It stores `settings.excluded_dirs` (default `.git`, `node_modules`, `target`, `.venv`, `__pycache__`), `settings.max_file_kb` (default 256), `settings.token_budget` (default 100000), up to 10 `recent` folders, the auto-saved `workspace`, and named `presets`. There is no settings screen; edit the file while the app is closed. Writes are atomic. A corrupt file is renamed to `config.json.bak` and defaults start fresh.

## Troubleshooting

- Folder row shows `root is not accessible` or an error -> check `ctxpack-cli distros`, the distro name, and that the path exists inside WSL. Other roots still scan.
- `/home/...` typed on Windows becomes a local path -> choose the distro in the top-left distro box first, or use a `\\wsl.localhost\<Distro>\...` path.
- Status says `folder overlaps existing root` -> remove the duplicate or containing root, or add a folder outside existing roots.
- Files are missing from the tree -> tick `Show ignored`; check excluded directories; dimmed `binary` or `large` files cannot be selected; raise `settings.max_file_kb` in the config file.
- Status or stderr names `skipped (contains NUL)`, `skipped (invalid UTF-8)`, `missing`, or `possible secret content redacted` -> Copy and Save read files fresh; the named file has NUL bytes, is not UTF-8, moved, or had secret-like lines redacted.
- Token count is red -> select fewer files or raise `settings.token_budget` in `config.json`.
- Copy reports clipboard unavailable or clipboard error -> retry, or use `Save…`. Status says `Save failed` or `cannot write` -> choose a writable output path.
- `Git changed` skipped a root -> use a Git repository root, or initialize Git in that folder.
- Config was reset -> a corrupt `config.json` was moved to `config.json.bak`; inspect or remove it and restart.
- Linux binary fails with a GLIBC version error -> rebuild from source on your machine; see [DEVELOPMENT.md](DEVELOPMENT.md).

**Warning:** check the output before pasting it into an AI service. Secret detection uses patterns and can miss secrets.

## License

ctxpack is licensed under the MIT License, Copyright (c) 2026 Alireza Sadeghi. See [LICENSE](LICENSE). Dependencies keep their own licenses. Slint `~1.19` is offered under GPL-3.0-only, the Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0, or the Slint Software License 3.0.5 (which requires a paid license plan). This app uses the royalty-free option; its attribution condition is displaying `AboutSlint` in an About screen or dialog, or a Slint attribution badge on a public webpage. This app shows `AboutSlint` in the `About` dialog.

Developers: [DEVELOPMENT.md](DEVELOPMENT.md). Specification: [SPEC.md](SPEC.md). Agent rules: [AGENTS.md](AGENTS.md).
