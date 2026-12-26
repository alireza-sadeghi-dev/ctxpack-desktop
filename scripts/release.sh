#!/usr/bin/env bash
# Builds Windows and Linux binaries and publishes a GitHub release. Version comes from Cargo.toml.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

die() { echo "ERROR: $*" >&2; exit 1; }
command -v gh >/dev/null || die "gh is missing: run scripts/dev-setup.sh"
gh auth status >/dev/null 2>&1 || die "run: gh auth login"
[ -z "$(git status --porcelain)" ] || die "commit your changes first"

V="v$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n1)"
[ "$V" != "v" ] || die "no version found in Cargo.toml"
if gh release view "$V" >/dev/null 2>&1; then die "release $V exists: raise version in Cargo.toml"; fi

WIN=x86_64-pc-windows-gnu
cargo test -q --locked
cargo build --release --locked
cargo build --release --locked --target "$WIN"
if [ -n "${WSL_DISTRO_NAME:-}" ]; then
  "target/$WIN/release/ctxpack-cli.exe" selftest-wsl --distro "$WSL_DISTRO_NAME"
fi

rm -rf dist
mkdir -p dist/linux dist/windows dist/release
cp target/release/ctxpack target/release/ctxpack-cli dist/linux/
cp "target/$WIN/release/ctxpack.exe" "target/$WIN/release/ctxpack-cli.exe" dist/windows/
cp LICENSE dist/linux/LICENSE
cp LICENSE dist/windows/LICENSE
python3 -m zipfile -c "dist/release/ctxpack-$V-windows-x86_64.zip" dist/windows/ctxpack.exe dist/windows/ctxpack-cli.exe dist/windows/LICENSE
tar -czf "dist/release/ctxpack-$V-linux-x86_64.tar.gz" -C dist/linux ctxpack ctxpack-cli LICENSE
(cd dist/release && sha256sum ctxpack-* > SHA256SUMS)

git push
gh release create "$V" dist/release/* --target "$(git rev-parse HEAD)" --title "$V" --generate-notes
