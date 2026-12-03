#!/usr/bin/env bash
# Environment check for SayAI development (run from Git Bash or by Claude Code).
set -uo pipefail

WORKER_MODEL="${SAYAI_WORKER_MODEL:-gpt-oss:20b}"
FAIL=0
ok()   { printf '  OK    %-14s %s\n' "$1" "$2"; }
bad()  { printf '  MISS  %-14s %s\n' "$1" "$2"; FAIL=1; }
warn() { printf '  WARN  %-14s %s\n' "$1" "$2"; }

check() {  # name, command, hint
  local out
  if out=$(eval "$2" 2>/dev/null | head -n 1) && [[ -n "$out" ]]; then ok "$1" "$out"; else bad "$1" "$3"; fi
}

echo "SayAI doctor"
check rustc   "rustc --version"            "install Rust (rustup)"
check cargo   "cargo --version"            "install Rust (rustup)"
check node    "node --version"             "install Node.js LTS"
check pnpm    "pnpm --version"             "corepack enable && corepack prepare pnpm@latest --activate"
check git     "git --version"              "install Git for Windows"
check cmake   "cmake --version"            "install CMake (needed to build whisper.cpp)"
check clang   "clang --version"            "install LLVM (bindgen needs libclang); set LIBCLANG_PATH"
check ollama  "ollama --version"           "install Ollama"
check aider   "aider --version"            "install aider"
check claude  "claude --version"           "install Claude Code"

if [[ -n "${VULKAN_SDK:-}" ]]; then ok vulkan-sdk "$VULKAN_SDK"; else warn vulkan-sdk "not set (only needed for GPU builds, ADR-011)"; fi
if [[ -n "${LIBCLANG_PATH:-}" ]]; then ok libclang "$LIBCLANG_PATH"; else warn libclang "LIBCLANG_PATH not set (bindgen may not find libclang)"; fi

if curl -s -m 5 "${OLLAMA_API_BASE:-http://127.0.0.1:11434}/api/tags" >/dev/null; then
  ok ollama-api "reachable"
  if ollama list 2>/dev/null | grep -q "^${WORKER_MODEL}"; then ok worker "$WORKER_MODEL pulled"; else bad worker "run: ollama pull $WORKER_MODEL"; fi
else
  bad ollama-api "not reachable; start the Ollama app"
fi

[[ "${OLLAMA_CONTEXT_LENGTH:-}" == "8192" ]] && ok ctx "OLLAMA_CONTEXT_LENGTH=8192" || warn ctx "OLLAMA_CONTEXT_LENGTH not 8192"
if [[ -n "${SAYAI_TEST_MODEL_DIR:-}" && -f "${SAYAI_TEST_MODEL_DIR}/ggml-tiny.en.bin" ]]; then
  ok test-model "$SAYAI_TEST_MODEL_DIR"
else
  warn test-model "SAYAI_TEST_MODEL_DIR missing or no ggml-tiny.en.bin (needed for --whisper tests)"
fi

git rev-parse --is-inside-work-tree >/dev/null 2>&1 && ok repo "git repository" || bad repo "run: git init"

if [[ $FAIL -eq 0 ]]; then echo "All required checks passed."; else echo "Some required tools are missing (see MISS lines)."; fi
exit $FAIL
