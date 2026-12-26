# ctxpack — agent rules

Native Rust + Slint desktop app that packs files from local or WSL folders into Markdown or XML for AI chats. Windows is the primary target; Linux is secondary.

## Read for what
- `SPEC.md`: specification and decisions.
- `README.md`: user docs; `README.fa.md` is the Persian translation.
- `DEVELOPMENT.md`: setup, daily commands, tests, checks, release, OpenCode.
- `AGENTS.md`: these rules.

## Autonomy
- No human is available. Never ask questions or wait for confirmation. Choose the simplest option that satisfies SPEC.md and note it under "Decisions".
- Never use sudo, interactive commands or `git push`.
- One task per session: change, test, verify, update SPEC.md, commit, stop.
- A behaviour change updates SPEC.md, and both READMEs if users can see it.
- Never weaken or delete a test to make it pass.
- Same error 3 times: change approach. If truly impossible, report the blocker and stop.
- Never commit dist/.

## Verify
- `cargo fmt --check`
- `cargo clippy -q --all-targets -- -D warnings`
- `cargo test -q`
- `bash scripts/ui-check.sh`
- Windows target when relevant: `cargo clippy -q --target x86_64-pc-windows-gnu -- -D warnings` and `cargo build --target x86_64-pc-windows-gnu`.

## Save tokens
- Read SPEC.md, then only the sections and source files you need. Search with `rg` first. Do not re-read a file you just wrote.
- Quiet commands: `cargo build -q --message-format=short 2>&1 | head -40`, `cargo test -q 2>&1 | tail -30`.
- Unsure about an API: read the crate source and examples in `~/.cargo/registry/src`. Do not guess Slint or crate APIs from memory.
- No subagents, no extra documents, no comments that restate the code.

## Code
- Files at most 350 lines. Only the dependencies in SPEC.md. No async runtime.
- No unwrap, expect or panic outside tests. Errors go to the status bar or stderr.
- The UI thread never does I/O and never spawns processes.
- `cfg(windows)` code lives only in `source.rs`, `main.rs`, and `sort.rs`.
