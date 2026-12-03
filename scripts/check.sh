#!/usr/bin/env bash
# Fast acceptance gate. Skips parts of the repo that don't exist yet, so it works from day one.
#   bash scripts/check.sh            # fmt, clippy, tests (no whisper), UI lint/typecheck/tests, type drift
#   bash scripts/check.sh --whisper  # also whisper.cpp integration tests (slow; needs SAYAI_TEST_MODEL_DIR)
#   SKIP_DESKTOP=1 bash scripts/check.sh   # skip the Tauri app crate (faster while iterating on crates)
set -euo pipefail

WHISPER=0
[[ "${1:-}" == "--whisper" ]] && WHISPER=1
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
SKIP_DESKTOP="${SKIP_DESKTOP:-0}"

step() { printf '\n==> %s\n' "$*"; }

if [[ -f Cargo.toml ]]; then
  step "cargo fmt --check"
  cargo fmt --all -- --check

  EXCLUDE=()
  if cargo metadata --no-deps --format-version 1 2>/dev/null | grep -q '"name":"sayai-desktop"'; then
    EXCLUDE=(--exclude sayai-desktop)
  fi

  step "cargo clippy (crates)"
  cargo clippy --workspace ${EXCLUDE[@]+"${EXCLUDE[@]}"} --all-targets -- -D warnings

  step "cargo test (crates)"
  cargo test --workspace ${EXCLUDE[@]+"${EXCLUDE[@]}"}

  if [[ ${#EXCLUDE[@]} -gt 0 && "$SKIP_DESKTOP" != "1" ]]; then
    step "cargo test -p sayai-desktop"
    cargo test -p sayai-desktop
  fi

  if [[ $WHISPER -eq 1 ]]; then
    step "whisper integration tests"
    : "${SAYAI_TEST_MODEL_DIR:?Set SAYAI_TEST_MODEL_DIR to the folder with ggml-tiny.en.bin or ggml-base.en.bin}"
    # whisper.cpp's C++ build hits MSVC's path-length limit (C1083) under a deep repo
    # path, so build it in a short target folder (ADR-011).
    WHISPER_TARGET="${SAYAI_WHISPER_TARGET:-}"
    if [[ -z "$WHISPER_TARGET" && "${OS:-}" == "Windows_NT" ]]; then
      # Prefer D: when present: C: on the dev laptop is small (it filled up 2026-12-04).
      if [[ -d "/d" ]]; then WHISPER_TARGET="D:/sxw"; else WHISPER_TARGET="C:/sxw"; fi
    fi
    CARGO_TARGET_DIR="${WHISPER_TARGET:-target}" \
      cargo test -p sayai-stt --features whisper -- --include-ignored --nocapture
  fi
else
  step "no Cargo.toml yet — skipping Rust checks"
fi

if [[ -f apps/desktop/package.json ]]; then
  step "UI lint / typecheck / tests"
  pnpm -C apps/desktop lint
  pnpm -C apps/desktop format:check
  pnpm -C apps/desktop typecheck
  pnpm -C apps/desktop test --run
else
  step "no apps/desktop yet — skipping UI checks"
fi

if [[ -x scripts/gen-types.sh && -d apps/desktop/src/lib/ipc/generated ]]; then
  step "generated TS types are up to date"
  bash scripts/gen-types.sh >/dev/null
  # Drift = regenerated files differ from what is staged/committed, or a new binding is untracked.
  # Staged bindings count as up to date, so the gate passes right before a commit.
  GEN=apps/desktop/src/lib/ipc/generated
  drift="$(git diff --name-status -- "$GEN")$(git ls-files --others --exclude-standard -- "$GEN")"
  if [[ -n "$drift" ]]; then
    echo "$drift"
    echo "Generated types changed: run scripts/gen-types.sh and commit the result."
    exit 1
  fi
fi

printf '\nAll checks passed.\n'
