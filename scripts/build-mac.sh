#!/usr/bin/env bash
# Builds the macOS app and .dmg on a Mac (T-134). Needs Xcode command line tools,
# Rust, Node 22 and pnpm.
#   bash scripts/build-mac.sh            # this Mac's architecture
#   bash scripts/build-mac.sh universal  # one .dmg for Apple Silicon + Intel
# Output: target/<target>/release/bundle/dmg/*.dmg
# Signing/notarisation: set APPLE_SIGNING_IDENTITY, APPLE_ID, APPLE_PASSWORD, APPLE_TEAM_ID
# first (docs/RELEASING.md); without them the app is unsigned (right-click › Open).
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ "${1:-}" == "universal" ]]; then
  rustup target add aarch64-apple-darwin x86_64-apple-darwin
  TARGET=universal-apple-darwin
  FEATURES=whisper,parakeet   # Metal can't be in a universal build's Intel half
else
  TARGET="$(uname -m | sed 's/arm64/aarch64/')-apple-darwin"
  if [[ "$TARGET" == aarch64-* ]]; then FEATURES=metal,parakeet; else FEATURES=whisper,parakeet; fi
fi

pnpm install --frozen-lockfile
# sherpa-onnx's build script copies its libraries here and fails if the folder is missing.
mkdir -p target/release/deps "target/$TARGET/release/deps"
pnpm -C apps/desktop tauri build --target "$TARGET" --features "$FEATURES"
ls -1 "target/$TARGET/release/bundle/dmg/"
