#!/usr/bin/env bash
# Run inside WSL (Ubuntu/Debian), in a folder holding AGENTS.md, SPEC.md and this file.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

die() { echo "ERROR: $*" >&2; exit 1; }
[ -f SPEC.md ] && [ -f AGENTS.md ] || die "SPEC.md and AGENTS.md must be next to run.sh"
case "$PWD" in /mnt/*) die "Move this folder into the Linux filesystem, e.g. ~/projects/ctxpack";; esac
command -v opencode >/dev/null || die "Install OpenCode v2 in WSL: curl -fsSL https://opencode.ai/v2/install | bash"

# 1) system packages (asks for your sudo password only if something is missing)
PKGS="build-essential pkg-config git curl jq ripgrep libfontconfig-dev libxkbcommon-dev
libxkbcommon-x11-0 libwayland-dev libgtk-3-dev mingw-w64 clang lld llvm"
MISSING=""
for p in $PKGS; do dpkg -s "$p" >/dev/null 2>&1 || MISSING="$MISSING $p"; done
if [ -n "$MISSING" ]; then
  sudo apt-get update
  sudo apt-get install -y $MISSING
fi

# 2) Rust
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
if ! command -v rustup >/dev/null; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | RUSTUP_INIT_SKIP_PATH_CHECK=yes sh -s -- -y
  . "$HOME/.cargo/env"
fi
rustup update stable
rustup component add rustfmt clippy
rustup target add x86_64-pc-windows-gnu x86_64-pc-windows-msvc

# 3) repository and permissions
[ -d .git ] || git init -q
git config user.name  >/dev/null || git config user.name  "ai-agent"
git config user.email >/dev/null || git config user.email "ai@localhost"
mkdir -p .opencode
[ -f .opencode/opencode.jsonc ] || cat > .opencode/opencode.jsonc <<'EOF'
{
  "$schema": "https://opencode.ai/config.json",
  "permissions": [
    { "action": "shell", "resource": "sudo *", "effect": "deny" },
    { "action": "shell", "resource": "git push *", "effect": "deny" }
  ]
}
EOF

# 4) one fresh session per milestone (small context = fewer tokens)
PROMPT="Follow AGENTS.md: do the first unfinished milestone of SPEC.md, verify it, update PROGRESS.md, commit, then stop."
status() { head -n1 PROGRESS.md 2>/dev/null || true; }
for i in $(seq 1 14); do
  case "$(status)" in "STATUS: DONE"*|"STATUS: BLOCKED"*) break;; esac
  echo "=== session $i ==="
  opencode run --auto "$PROMPT"
done
echo; head -n 30 PROGRESS.md 2>/dev/null || echo "No PROGRESS.md was created."
