// Writes a placeholder SayAI logo (rounded square + mic glyph) as a 1024px PNG.
// Used only until the real SayAI identity exists (ADR-014). Usage: node scripts/make-placeholder-logo.mjs <out.png>
import { deflateSync } from "node:zlib";
import { writeFileSync } from "node:fs";

const N = 1024;
const out = process.argv[2] ?? "assets/brand/logo-placeholder.png";
const row = N * 4 + 1;
const px = Buffer.alloc(N * row);

function inRoundedSquare(x, y, r, m) {
  const a = m, b = N - m;
  if (x < a || x >= b || y < a || y >= b) return false;
  const cx = Math.min(Math.max(x, a + r), b - r);
  const cy = Math.min(Math.max(y, a + r), b - r);
  return (x - cx) ** 2 + (y - cy) ** 2 <= r * r;
}

function isMic(x, y) {
  const capsule = (Math.abs(x - 512) <= 110 && y >= 250 && y <= 560)
    || (x - 512) ** 2 + (y - 250) ** 2 <= 110 * 110
    || (x - 512) ** 2 + (y - 560) ** 2 <= 110 * 110;
  const d = Math.hypot(x - 512, y - 560);
  const arc = y >= 560 && d >= 170 && d <= 215;
  const stem = Math.abs(x - 512) <= 22 && y >= 770 && y <= 830;
  const base = Math.abs(x - 512) <= 120 && y >= 810 && y <= 850;
  return capsule || arc || stem || base;
}

for (let y = 0; y < N; y++) {
  for (let x = 0; x < N; x++) {
    const o = y * row + 1 + x * 4;
    if (!inRoundedSquare(x, y, 200, 40)) continue;
    const c = isMic(x, y) ? [255, 255, 255] : [79, 70, 229];
    px[o] = c[0]; px[o + 1] = c[1]; px[o + 2] = c[2]; px[o + 3] = 255;
  }
}

const table = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
function crc(buf) {
  let r = ~0;
  for (const v of buf) r = table[(r ^ v) & 255] ^ (r >>> 8);
  return ~r >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type), data]);
  const sum = Buffer.alloc(4); sum.writeUInt32BE(crc(body));
  return Buffer.concat([len, body, sum]);
}
const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(N, 0); ihdr.writeUInt32BE(N, 4); ihdr[8] = 8; ihdr[9] = 6;
writeFileSync(out, Buffer.concat([
  Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
  chunk("IHDR", ihdr), chunk("IDAT", deflateSync(px)), chunk("IEND", Buffer.alloc(0)),
]));
console.log(`wrote ${out}`);
