#!/usr/bin/env bash
# Restores everything needed to develop ctxpack (WSL / Ubuntu / Debian). Safe to run again.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."

PKGS="build-essential pkg-config git curl jq ripgrep libfontconfig-dev libxkbcommon-dev
libxkbcommon-x11-0 libwayland-dev libgtk-3-dev mingw-w64 gh"
MISSING=""
for p in $PKGS; do dpkg -s "$p" >/dev/null 2>&1 || MISSING="$MISSING $p"; done
if [ -n "$MISSING" ]; then
  sudo apt-get update
  sudo apt-get install -y $MISSING
fi

[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
if ! command -v rustup >/dev/null; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | RUSTUP_INIT_SKIP_PATH_CHECK=yes sh -s -- -y
  . "$HOME/.cargo/env"
fi
rustup component add rustfmt clippy
rustup target add x86_64-pc-windows-gnu

if command -v npx >/dev/null; then
  if [ -f skills-lock.json ]; then
    npx -y skills experimental_install
  else
    npx -y skills add slint-ui/ai-plugins --skill slint -a opencode -y
  fi
else
  echo "WARNING: Node.js (npx) not found, so AI skills were not restored."
fi

command -v opencode >/dev/null || echo "NOTE: OpenCode v2: curl -fsSL https://opencode.ai/v2/install | bash"
echo "Done. See DEVELOPMENT.md."
