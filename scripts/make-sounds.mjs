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
      const tone =
        Math.sin(2 * Math.PI * hz * t) +
        0.25 * Math.sin(2 * Math.PI * hz * 2 * t);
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

/**
 * "Boop", shaped after the developer's own recording (2026-12-06), measured in 10 ms
 * steps: a quiet lip-closed hum (the "b") at ~140 Hz dipping to ~120, then the "oo"
 * swells to full at 160 ms while the pitch RISES 136 → 186 Hz, eases off, and stops
 * abruptly at ~260 ms (the "p"). In the voice the 2nd harmonic is about twice the
 * fundamental. Keyframes: [ms, loudness 0..1, pitch Hz (voice), 2nd-harmonic level].
 */
const BOOP_SHAPE = [
  [0, 0, 148, 0.8],
  [12, 0.15, 146, 0.8],
  [40, 0.17, 124, 1.1],
  [80, 0.16, 120, 1.2],
  [100, 0.27, 136, 1.3],
  [130, 0.6, 150, 2.0],
  [160, 1.0, 159, 2.0],
  [190, 0.62, 177, 1.4],
  [220, 0.45, 186, 0.9],
  [245, 0.24, 186, 0.7],
  [258, 0.0, 184, 0.7], // "p": the lips close
];

/** Voice-shaped "boop" with every pitch multiplied by `transpose`. */
function boop(transpose, totalMs = 280) {
  const n = Math.round((RATE * totalMs) / 1000);
  const out = new Float32Array(n);
  // Smooth (cosine) interpolation between keyframes, so nothing clicks.
  const at = (ms, col) => {
    const k = BOOP_SHAPE;
    if (ms <= k[0][0]) return k[0][col];
    for (let j = 1; j < k.length; j++) {
      if (ms <= k[j][0]) {
        const u = (ms - k[j - 1][0]) / (k[j][0] - k[j - 1][0]);
        const w = (1 - Math.cos(Math.PI * u)) / 2;
        return k[j - 1][col] + (k[j][col] - k[j - 1][col]) * w;
      }
    }
    return k[k.length - 1][col];
  };
  let phase = 0;
  for (let i = 0; i < n; i++) {
    const ms = (i / RATE) * 1000;
    const level = at(ms, 1);
    const hz = at(ms, 2) * transpose;
    const h2 = at(ms, 3);
    phase += (2 * Math.PI * hz) / RATE;
    const tone =
      Math.sin(phase) +
      h2 * Math.sin(2 * phase) +
      0.15 * Math.sin(3 * phase) +
      0.1 * Math.sin(4 * phase);
    out[i] = tone * level;
  }
  const peak = out.reduce((m, v) => Math.max(m, Math.abs(v)), 0) || 1;
  return out.map((v) => (v / peak) * 0.89);
}

function wav(samples) {
  const data = Buffer.alloc(samples.length * 2);
  samples.forEach((s, i) =>
    data.writeInt16LE(Math.round(Math.max(-1, Math.min(1, s)) * 32767), i * 2),
  );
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
  // "Boop" (listening): the recorded shape, half an octave up for small speakers.
  start: boop(1.5),
  // Stop (done): the same boop, a little lower.
  stop: boop(1.2),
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
