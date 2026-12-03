#!/usr/bin/env bash
set -uo pipefail

# Default directory
dir="tests/fixtures"

# Parse arguments
while [[ $# -gt 0 ]]; do
  case "$1" in
    --dir) dir="$2"; shift 2;;
    *) echo "Usage: $0 [--dir <folder>]" >&2; exit 2;;
  esac
done

# Helpers to read little‑endian values
u32() { od -An -tu4 -j "$2" -N4 "$1" | tr -d ' \n'; }
u16() { od -An -tu2 -j "$2" -N2 "$1" | tr -d ' \n'; }
tag() { od -An -c -j "$2" -N4 "$1" | tr -d ' \n'; }

# Check a single WAV file
check_file() {
  local file="$1"
  local rel="$2"
  local fail=0

  if [[ ! -f "$file" ]]; then
    echo "MISSING  $rel"
    return 1
  fi

  local size
  size=$(stat -c%s "$file")

  if [[ "$(tag "$file" 0)" != RIFF || "$(tag "$file" 8)" != WAVE ]]; then
    echo "INVALID  $rel (not RIFF/WAVE)"
    return 1
  fi

  local pos=12 fmt_found=0 data_found=0
  local audio_fmt=0 channels=0 rate=0 bits=0 data_size=0
  local i=0
  while (( pos+8 <= size && i<64 )); do
    local id=$(tag "$file" "$pos")
    local sz=$(u32 "$file" $((pos+4)))
    case "$id" in
      fmt ) fmt_found=1
            audio_fmt=$(u16 "$file" $((pos+8)))
            channels=$(u16 "$file" $((pos+10)))
            rate=$(u32 "$file" $((pos+12)))
            bits=$(u16 "$file" $((pos+22)))
            ;;
      data ) data_found=1; data_size=$sz ;;
    esac
    pos=$((pos+8+sz+ (sz%2)))
    ((i++))
  done

  if (( fmt_found == 0 || data_found == 0 )); then
    echo "INVALID  $rel (no fmt or data chunk)"
    return 1
  fi

  if (( audio_fmt!=1 || bits!=16 )); then
    echo "INVALID  $rel (need 16-bit PCM, got format=$audio_fmt bits=$bits)"
    return 1
  fi

  # Seconds with two decimals
  local cs=$((data_size*100/(rate*channels*2)))
  printf 'OK       %s  %d Hz  %d ch  %d.%02d s\n' "$rel" "$rate" "$channels" $((cs/100)) $((cs%100))
  return 0
}

fail=0
required=("hello_en_3s.wav" "bench_en_10s.wav" "silence_2s.wav" "note_en_20s.wav")
for f in "${required[@]}"; do
  check_file "$dir/$f" "$f" || fail=1
done

# 16k folder checks
dir16="$dir/16k"
if [[ -d "$dir16" ]]; then
  for f in "$dir16"/*.wav; do
    [[ ! -e "$f" ]] && continue
    rel=${f#$dir/}
    if ! check_file "$f" "$rel"; then
      echo "INVALID  $rel (need 16000 Hz mono)"
      fail=1
    else
      # Re‑check rate and channels
      local rate=$(u32 "$f" 28)  # offset 28 = sample_rate
      local channels=$(u16 "$f" 22)  # offset 22 = channels
      if (( rate!=16000 || channels!=1 )); then
        echo "INVALID  $rel (need 16000 Hz mono)"
        fail=1
      fi
    fi
  done
fi

if (( fail )); then
  echo "Fixture check failed."
  exit 1
else
  echo "All fixtures OK."
  exit 0
fi
