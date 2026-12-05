// Writes SayAI's cue sounds (T-104) as 16-bit mono WAV files. Original, generated here:
// short soft sine chimes with smooth envelopes so they never click.
// Usage: node scripts/make-sounds.mjs [outDir]
import { mkdirSync, writeFileSync } from "node:fs";

const RATE = 44_100;
const outDir = process.argv[2] ?? "apps/desktop/src-tauri/sounds";

/** One note: frequency (Hz), start (ms), length (ms), peak (0..1). */
function render(notes, totalMs) {
  const n = Math.round((RATE * totalMs) / 1000);
  const out = new Float32Array(n);
  for (const { hz, at, ms, amp } of notes) {
    const start = Math.round((RATE * at) / 1000);
    const len = Math.round((RATE * ms) / 1000);
    for (let i = 0; i < len && start + i < n; i++) {
      const t = i / RATE;
      const attack = Math.min(1, i / (RATE * 0.006)); // 6 ms fade-in
      const decay = Math.exp((-4.5 * i) / len); // bell-like tail
      const tone = Math.sin(2 * Math.PI * hz * t) + 0.25 * Math.sin(2 * Math.PI * hz * 2 * t);
      out[start + i] += (tone / 1.25) * amp * attack * decay;
    }
  }
  // Final 8 ms fade-out.
  const fade = Math.round(RATE * 0.008);
  for (let i = 0; i < fade; i++) out[n - 1 - i] *= i / fade;
  // Normalise to a 0.89 peak (-1 dBFS): quieter cues were inaudible at the default volume.
  const peak = out.reduce((m, v) => Math.max(m, Math.abs(v)), 0) || 1;
  return out.map((v) => (v / peak) * 0.89);
}

function wav(samples) {
  const data = Buffer.alloc(samples.length * 2);
  samples.forEach((s, i) => data.writeInt16LE(Math.round(Math.max(-1, Math.min(1, s)) * 32767), i * 2));
  const h = Buffer.alloc(44);
  h.write("RIFF", 0);
  h.writeUInt32LE(36 + data.length, 4);
  h.write("WAVEfmt ", 8);
  h.writeUInt32LE(16, 16);
  h.writeUInt16LE(1, 20);
  h.writeUInt16LE(1, 22);
  h.writeUInt32LE(RATE, 24);
  h.writeUInt32LE(RATE * 2, 28);
  h.writeUInt16LE(2, 32);
  h.writeUInt16LE(16, 34);
  h.write("data", 36);
  h.writeUInt32LE(data.length, 40);
  return Buffer.concat([h, data]);
}

const cues = {
  // Rising fifth: "listening".
  start: render(
    [
      { hz: 659.25, at: 0, ms: 110, amp: 0.45 },
      { hz: 987.77, at: 70, ms: 140, amp: 0.45 },
    ],
    220,
  ),
  // Falling fifth: "got it".
  stop: render(
    [
      { hz: 987.77, at: 0, ms: 110, amp: 0.4 },
      { hz: 659.25, at: 70, ms: 140, amp: 0.4 },
    ],
    220,
  ),
  // Low double tone: "something went wrong".
  error: render(
    [
      { hz: 329.63, at: 0, ms: 120, amp: 0.5 },
      { hz: 311.13, at: 140, ms: 160, amp: 0.5 },
    ],
    310,
  ),
};

mkdirSync(outDir, { recursive: true });
for (const [name, samples] of Object.entries(cues)) {
  const file = `${outDir}/${name}.wav`;
  writeFileSync(file, wav(samples));
  console.log(`wrote ${file}`);
}
