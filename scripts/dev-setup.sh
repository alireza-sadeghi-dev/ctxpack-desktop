#!/usr/bin/env bash
# Restores everything needed to develop ctxpack (WSL / Ubuntu / Debian). Safe to run again.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."

RUSTUP_VERSION="1.29.4"
RUST_VERSION="1.101.0"
SKILLS_VERSION="1.12.2"
SKILL_COMMIT="c2991ef3275c01ff92e74e44fecd623ec6aca621"
SKILL_HASH="963937e48cb017008dfd9c153e26069e278a3ee7504e7958ef753fd48a5e6275"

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
  case "$(uname -m)" in
    x86_64) TARGET="x86_64-unknown-linux-gnu"; SHA="dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13" ;;
    aarch64|arm64) TARGET="aarch64-unknown-linux-gnu"; SHA="62688ed6e38d7331725d3d7d6029811188350be85d74f07f6edf22929a8a9125" ;;
    *) echo "ERROR: unsupported architecture $(uname -m) for pinned rustup-init" >&2; exit 1 ;;
  esac
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT
  URL="https://static.rust-lang.org/rustup/archive/${RUSTUP_VERSION}/${TARGET}/rustup-init"
  curl --proto '=https' --tlsv1.2 -fsSL --output "$TMP/rustup-init" "$URL"
  printf '%s  %s\n' "$SHA" "$TMP/rustup-init" | sha256sum -c -
  chmod +x "$TMP/rustup-init"
  RUSTUP_INIT_SKIP_PATH_CHECK=yes "$TMP/rustup-init" -y --default-toolchain "$RUST_VERSION" --profile minimal
  rm -rf "$TMP"
  trap - EXIT
  . "$HOME/.cargo/env"
fi
rustup toolchain install "$RUST_VERSION" --profile minimal
rustup default "$RUST_VERSION"
rustup component add rustfmt clippy
rustup target add x86_64-pc-windows-gnu

if command -v npx >/dev/null; then
  if [ -f skills-lock.json ]; then
    npx -y "skills@${SKILLS_VERSION}" install --frozen-lockfile -a opencode
  else
    npx -y "skills@${SKILLS_VERSION}" add "https://github.com/slint-ui/ai-plugins/tree/${SKILL_COMMIT}" --skill slint -a opencode -y
  fi
  SKILL_HASH="$SKILL_HASH" node <<'NODE'
const crypto = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const dir = ".agents/skills/slint";
const excludedFiles = new Set(["metadata.json"]);
const excludedDirs = new Set([".git", "__pycache__", "__pypackages__"]);
function collect(current, prefix, out) {
  for (const entry of fs.readdirSync(current, { withFileTypes: true })) {
    if (excludedFiles.has(entry.name) || (entry.isDirectory() && excludedDirs.has(entry.name))) continue;
    const full = path.join(current, entry.name);
    const rel = prefix + entry.name;
    if (entry.isDirectory()) collect(full, rel + "/", out);
    else if (entry.isFile()) out.push({ path: rel, content: fs.readFileSync(full) });
  }
}
const files = [];
collect(dir, "", files);
const entries = files.map((file) => {
  let content = file.content;
  if (!content.includes(0) && content.includes("\r\n")) {
    content = Buffer.from(content.toString("latin1").replaceAll("\r\n", "\n"), "latin1");
  }
  return { path: Buffer.from(file.path.split("\\").join("/"), "utf-8"), content };
});
entries.sort((a, b) => Buffer.compare(a.path, b.path));
const hash = crypto.createHash("sha256");
for (const { path: filePath, content } of entries) {
  hash.update(filePath);
  hash.update("\0");
  hash.update(String(content.length));
  hash.update("\0");
  hash.update(content);
}
const actual = hash.digest("hex");
if (actual !== process.env.SKILL_HASH) {
  console.error(`ERROR: .agents/skills/slint hash mismatch: expected ${process.env.SKILL_HASH}, got ${actual}`);
  process.exit(1);
}
NODE
else
  echo "WARNING: Node.js (npx) not found, so AI skills were not restored."
fi

command -v opencode >/dev/null || echo "NOTE: OpenCode v2 is not installed; verify and run the installer from https://opencode.ai/docs before use."
echo "Done. See DEVELOPMENT.md."
