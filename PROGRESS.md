STATUS: IN PROGRESS

- [x] **M0 skeleton**: crate, `.gitignore`, empty window, `scripts/ui-check.sh` working, and both builds proven (`cargo build` and `cargo build --target x86_64-pc-windows-gnu`).
- [ ] **M1 core**
- [ ] **M2 CLI and real WSL proof**
- [ ] **M3 GUI core**
- [ ] **M4 GUI rest**
- [ ] **M5 release**

## Decisions
- `default-run = "ctxpack"` so SPEC §12's bare `cargo run -- ...` selects the GUI binary.
- `slint` is `~1.19` with feature `unstable-winit-030`; `slint-build` is a build dependency.
- `build.rs` reports Slint compile errors with `eprintln!` + exit instead of `unwrap`/`expect`.
- All SPEC dependencies are declared from the start; unused-dependency warnings are expected until later milestones use them.
- `scripts/ui-check.sh` verifies MCP startup, window/element tree and a decoded PNG screenshot now; fuller UI assertions come with M3/M4.
- Slint skill installed with `npx -y skills add slint-ui/ai-plugins --skill slint -a opencode -y` and read before writing `.slint`.

## Unverified
- Windows binary is cross-compiled for `x86_64-pc-windows-gnu` but not executed here.
- Window appearance was only checked headlessly through MCP and PNG header validation, not visually.
