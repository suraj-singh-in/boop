#!/usr/bin/env bash
# Hand one small task to the local worker model (aider + Ollama), then run its acceptance check.
#
# Usage:
#   bash scripts/delegate.sh T-016 --accept "cargo test -p sayai-core normalize" \
#        --msg-file .sayai-agent/msg/T-016.md crates/sayai-core/src/normalize.rs crates/sayai-core/src/lib.rs
#
# Options:
#   --accept "<cmd>"     Command that decides success (required)
#   --msg-file <path>    Task message for the worker (required; see CLAUDE.md §4.1)
#   --model <name>       aider model name (default: ollama_chat/gpt-oss:20b)
#   --retry              Keep existing uncommitted changes in the listed files (attempt 2/3)
#   --timeout <sec>      Max seconds for the aider run (default 1800)
#
# Exit codes: 0 = accept passed, 1 = accept failed, 2 = worker/tool error, 3 = usage error
set -uo pipefail

MODEL="ollama_chat/gpt-oss:20b"
ACCEPT=""
MSG_FILE=""
RETRY=0
TIMEOUT_SEC=1800
FILES=()

die_usage() { echo "delegate.sh: $*" >&2; exit 3; }

[[ $# -ge 1 ]] || die_usage "missing task id"
TASK="$1"; shift
[[ "$TASK" =~ ^T-[A-Z0-9]+$ ]] || die_usage "task id must look like T-016"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --accept)   ACCEPT="${2:-}"; shift 2 ;;
    --msg-file) MSG_FILE="${2:-}"; shift 2 ;;
    --model)    MODEL="${2:-}"; shift 2 ;;
    --retry)    RETRY=1; shift ;;
    --timeout)  TIMEOUT_SEC="${2:-1800}"; shift 2 ;;
    --*)        die_usage "unknown option $1" ;;
    *)          FILES+=("$1"); shift ;;
  esac
done

[[ -n "$ACCEPT" ]]   || die_usage "--accept is required"
[[ -f "$MSG_FILE" ]] || die_usage "--msg-file not found: $MSG_FILE"
[[ ${#FILES[@]} -ge 1 ]] || die_usage "list at least one file the worker may change"
[[ ${#FILES[@]} -le 5 ]] || die_usage "too many files (${#FILES[@]}); split the task (max 3 recommended)"
[[ ${#FILES[@]} -le 3 ]] || echo "WARNING: ${#FILES[@]} files; small models do best with <= 3"

git rev-parse --is-inside-work-tree >/dev/null 2>&1 || { echo "Not a git repository" >&2; exit 2; }
command -v aider  >/dev/null 2>&1 || { echo "aider not found on PATH" >&2; exit 2; }
command -v ollama >/dev/null 2>&1 || { echo "ollama not found on PATH" >&2; exit 2; }

OLLAMA_URL="${OLLAMA_API_BASE:-http://127.0.0.1:11434}"
if ! curl -s -m 5 "$OLLAMA_URL/api/tags" >/dev/null; then
  echo "Ollama is not reachable at $OLLAMA_URL. Start the Ollama app (or 'ollama serve') and retry." >&2
  exit 2
fi

# Refuse to overwrite unrelated uncommitted work in the listed files on a first attempt.
if [[ $RETRY -eq 0 ]]; then
  DIRTY=$(git status --porcelain -- "${FILES[@]}" 2>/dev/null)
  if [[ -n "$DIRTY" ]]; then
    echo "Listed files have uncommitted changes. Commit/restore them, or pass --retry:" >&2
    echo "$DIRTY" >&2
    exit 3
  fi
fi

LOG_DIR=".sayai-agent/logs"
mkdir -p "$LOG_DIR"
ATTEMPT=$(( $(ls "$LOG_DIR" 2>/dev/null | grep -c "^${TASK}-attempt[0-9]*-aider\.log$") + 1 ))
STAMP="${TASK}-attempt${ATTEMPT}"
AIDER_LOG="$LOG_DIR/${STAMP}-aider.log"
ACCEPT_LOG="$LOG_DIR/${STAMP}-accept.log"

BEFORE=$(git status --porcelain | sort)

echo "==> [$TASK] attempt $ATTEMPT · model $MODEL · files: ${FILES[*]}"
START=$(date +%s)
# aider prints Unicode; the Windows console default (cp1252) crashes it mid-run.
export PYTHONUTF8=1 PYTHONIOENCODING=utf-8
timeout "$TIMEOUT_SEC" aider --model "$MODEL" --message-file "$MSG_FILE" "${FILES[@]}" >"$AIDER_LOG" 2>&1
AIDER_RC=$?
END=$(date +%s)

# Free RAM before any compile/test: unload the worker model.
OLLAMA_MODEL_NAME="${MODEL#ollama_chat/}"
OLLAMA_MODEL_NAME="${OLLAMA_MODEL_NAME#ollama/}"
ollama stop "$OLLAMA_MODEL_NAME" >/dev/null 2>&1 || true

if [[ $AIDER_RC -eq 124 ]]; then
  echo "RESULT: WORKER_TIMEOUT after ${TIMEOUT_SEC}s (log: $AIDER_LOG)"
  exit 2
elif [[ $AIDER_RC -ne 0 ]] || grep -q "^Traceback (most recent call last)" "$AIDER_LOG"; then
  echo "RESULT: WORKER_ERROR rc=$AIDER_RC (log: $AIDER_LOG)"
  tail -n 30 "$AIDER_LOG"
  exit 2
fi

AFTER=$(git status --porcelain | sort)
CHANGED=$(comm -13 <(echo "$BEFORE") <(echo "$AFTER") | sed 's/^...//')

# Report anything changed outside the allowed list.
OUT_OF_SCOPE=""
while IFS= read -r f; do
  [[ -z "$f" ]] && continue
  allowed=0
  for a in "${FILES[@]}"; do [[ "$f" == "$a" ]] && allowed=1; done
  [[ $allowed -eq 0 ]] && OUT_OF_SCOPE+="$f"$'\n'
done <<< "$CHANGED"

echo "==> worker finished in $((END-START))s"
echo "--- diff stat (listed files)"
git diff --stat -- "${FILES[@]}"
git status --porcelain -- "${FILES[@]}" | grep '^??' || true
if [[ -n "$OUT_OF_SCOPE" ]]; then
  echo "--- OUT OF SCOPE changes (restore these with: git restore <file> / delete if new):"
  echo -n "$OUT_OF_SCOPE"
fi

echo "==> accept: $ACCEPT"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
bash -c "$ACCEPT" >"$ACCEPT_LOG" 2>&1
ACCEPT_RC=$?
echo "--- accept output (last 40 lines; full log: $ACCEPT_LOG)"
tail -n 40 "$ACCEPT_LOG"

if [[ $ACCEPT_RC -eq 0 ]]; then
  echo "RESULT: PASS ($STAMP)"
  exit 0
else
  echo "RESULT: FAIL rc=$ACCEPT_RC ($STAMP)"
  exit 1
fi
