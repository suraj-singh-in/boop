// Turns any 16-bit PCM WAV into a Boop cue: mono, 44.1 kHz, trimmed, faded out and
// normalised to the same -1 dBFS peak as the other cues (quiet cues were inaudible).
//
//   node scripts/prepare-cue.mjs <in.wav> <out.wav> [length-ms=300]
//
// Used for the start/stop cues (apps/desktop/src-tauri/sounds), made from a beep the
// developer supplied on 2026-12-06. scripts/make-sounds.mjs makes only error.wav now.
import { readFileSync, writeFileSync } from "node:fs";

const [input, output, lengthArg] = process.argv.slice(2);
if (!input || !output) {
  console.error(
    "usage: node scripts/prepare-cue.mjs <in.wav> <out.wav> [length-ms]",
  );
  process.exit(1);
}
const RATE = 44100;
const lengthMs = Number(lengthArg ?? 300);
const FADE_MS = 30;
const PEAK = 0.89; // -1 dBFS

const b = readFileSync(input);
if (
  b.toString("ascii", 0, 4) !== "RIFF" ||
  b.toString("ascii", 8, 12) !== "WAVE"
) {
  throw new Error("not a WAV file");
}
let off = 12;
let fmt;
let data;
while (off + 8 <= b.length) {
  const id = b.toString("ascii", off, off + 4);
  const size = b.readUInt32LE(off + 4);
  if (id === "fmt ") {
    fmt = {
      format: b.readUInt16LE(off + 8),
      channels: b.readUInt16LE(off + 10),
      rate: b.readUInt32LE(off + 12),
      bits: b.readUInt16LE(off + 22),
    };
  } else if (id === "data") {
    data = { start: off + 8, size };
    break;
  }
  off += 8 + size + (size % 2);
}
if (!fmt || !data) throw new Error("WAV without fmt/data chunk");
if (fmt.format !== 1 || fmt.bits !== 16)
  throw new Error("only 16-bit PCM WAV is supported");

// Mono at the source rate.
const frames = Math.floor(data.size / (2 * fmt.channels));
const mono = new Float32Array(frames);
for (let i = 0; i < frames; i++) {
  let sum = 0;
  for (let c = 0; c < fmt.channels; c++) {
    sum += b.readInt16LE(data.start + (i * fmt.channels + c) * 2) / 32768;
  }
  mono[i] = sum / fmt.channels;
}

// Resample (linear) to 44.1 kHz, keeping only the first `lengthMs`.
const outLen = Math.min(
  Math.round((RATE * lengthMs) / 1000),
  Math.floor((frames * RATE) / fmt.rate),
);
const out = new Float32Array(outLen);
const ratio = fmt.rate / RATE;
for (let i = 0; i < outLen; i++) {
  const pos = i * ratio;
  const j = Math.floor(pos);
  const frac = pos - j;
  const a = mono[Math.min(j, frames - 1)];
  const c = mono[Math.min(j + 1, frames - 1)];
  out[i] = a + (c - a) * frac;
}

// Fade out so the cut doesn't click, then normalise.
const fade = Math.min(outLen, Math.round((RATE * FADE_MS) / 1000));
for (let i = 0; i < fade; i++) out[outLen - 1 - i] *= i / fade;
const peak = out.reduce((m, v) => Math.max(m, Math.abs(v)), 0) || 1;

const pcm = Buffer.alloc(outLen * 2);
for (let i = 0; i < outLen; i++) {
  const v = Math.max(-1, Math.min(1, (out[i] / peak) * PEAK));
  pcm.writeInt16LE(Math.round(v * 32767), i * 2);
}
const h = Buffer.alloc(44);
h.write("RIFF", 0);
h.writeUInt32LE(36 + pcm.length, 4);
h.write("WAVE", 8);
h.write("fmt ", 12);
h.writeUInt32LE(16, 16);
h.writeUInt16LE(1, 20);
h.writeUInt16LE(1, 22);
h.writeUInt32LE(RATE, 24);
h.writeUInt32LE(RATE * 2, 28);
h.writeUInt16LE(2, 32);
h.writeUInt16LE(16, 34);
h.write("data", 36);
h.writeUInt32LE(pcm.length, 40);
writeFileSync(output, Buffer.concat([h, pcm]));
console.log(
  `wrote ${output}: ${lengthMs} ms, peak ${peak.toFixed(3)} → ${PEAK}`,
);
