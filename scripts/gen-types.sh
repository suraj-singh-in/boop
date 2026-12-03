#!/usr/bin/env bash
# Regenerate TypeScript bindings from Rust types in sayai-core (ts-rs).
set -euo pipefail
OUT_DIR="$(pwd)/apps/desktop/src/lib/ipc/generated"
mkdir -p "$OUT_DIR"
export TS_RS_EXPORT_DIR="$OUT_DIR"
cargo test -p sayai-core export_bindings --quiet
echo "TypeScript bindings written to $OUT_DIR"
