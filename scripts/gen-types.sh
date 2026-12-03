#!/usr/bin/env bash
# Regenerate TypeScript bindings from Rust types (ts-rs) into apps/desktop/src/lib/ipc/generated.
# Old .ts files are removed first so a renamed or deleted Rust type doesn't leave a stale binding.
# The export folder itself comes from .cargo/config.toml (TS_RS_EXPORT_DIR).
set -euo pipefail
cd "$(dirname "$0")/.."

OUT_DIR="apps/desktop/src/lib/ipc/generated"
mkdir -p "$OUT_DIR"
find "$OUT_DIR" -maxdepth 1 -type f -name '*.ts' -delete

export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
cargo test -p sayai-core --lib export_bindings --quiet >/dev/null

count=$(find "$OUT_DIR" -maxdepth 1 -type f -name '*.ts' | wc -l)
if (( count == 0 )); then
  echo "gen-types: no bindings were written to $OUT_DIR" >&2
  exit 1
fi
echo "Wrote $count TypeScript bindings to $OUT_DIR"
