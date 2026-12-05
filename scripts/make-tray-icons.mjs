// Writes tray-error.png (amber "!"). The idle/recording/processing icons are the brand mark
// (assets/brand/sayai-mark.svg) on a state-coloured tile, rendered at 32 px with
// `pnpm tauri icon <tile.svg> -o <dir>` and copied from <dir>/32x32.png.
// Previously: writes the four tray icons (32x32 RGBA PNG) used by apps/desktop/src-tauri/src/tray.rs.
// Usage: node scripts/make-tray-icons.mjs [outDir]
import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";

const N = 32;
const SS = 4; // supersampling per axis for smooth edges
const outDir = process.argv[2] ?? "apps/desktop/src-tauri/icons";
const C = N / 2;

const hex = (h) => [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)];
const WHITE = [255, 255, 255];

// Each shape returns an [r,g,b] colour for a point inside the icon, or null for transparent.
// Design: the app mark (five sound bars) in white on a rounded tile whose colour shows the
// state. Readable at 16 px in light and dark taskbars.

/** Inside a rounded square inset by 1 px with corner radius 7. */
function inTile(x, y) {
  const lo = 1, hi = N - 1, r = 7;
  const cx = Math.min(Math.max(x, lo + r), hi - r);
  const cy = Math.min(Math.max(y, lo + r), hi - r);
  return x >= lo && x <= hi && y >= lo && y <= hi && Math.hypot(x - cx, y - cy) <= r;
}

/** Five rounded vertical bars, tallest in the middle (the SayAI mark). */
const BAR_HEIGHTS = [8, 14, 20, 14, 8];
function inBars(x, y) {
  const w = 3, gap = 2; // whole pixels keep the bars crisp at 32 px
  const total = BAR_HEIGHTS.length * w + (BAR_HEIGHTS.length - 1) * gap;
  const left = Math.round(C - total / 2);
  for (let i = 0; i < BAR_HEIGHTS.length; i++) {
    const x0 = left + i * (w + gap);
    const h = BAR_HEIGHTS[i];
    const y0 = C - h / 2, y1 = C + h / 2, rx = w / 2;
    if (x < x0 || x > x0 + w) continue;
    // Pill: straight middle, round caps.
    const cy = Math.min(Math.max(y, y0 + rx), y1 - rx);
    if (Math.hypot(x - (x0 + rx), y - cy) <= rx) return true;
  }
  return false;
}

const tile = (bg) => (x, y) => (!inTile(x, y) ? null : inBars(x, y) ? WHITE : hex(bg));

const shapes = {
  idle: tile("#0F766E"),
  recording: tile("#DC2626"),
  processing: tile("#14B8A6"),
  error: (x, y) => {
    if (!inTile(x, y)) return null;
    const bar = Math.abs(x - C) <= 2 && y >= 7 && y <= 19;
    const dot = Math.hypot(x - C, y - 24) <= 2.3;
    return bar || dot ? WHITE : hex("#B45309");
  },
};

function render(shape) {
  const row = N * 4 + 1;
  const px = Buffer.alloc(N * row);
  for (let y = 0; y < N; y++) {
    for (let x = 0; x < N; x++) {
      let r = 0, g = 0, b = 0, hits = 0;
      for (let sy = 0; sy < SS; sy++) {
        for (let sx = 0; sx < SS; sx++) {
          const c = shape(x + (sx + 0.5) / SS, y + (sy + 0.5) / SS);
          if (c) { r += c[0]; g += c[1]; b += c[2]; hits++; }
        }
      }
      if (hits === 0) continue;
      const o = y * row + 1 + x * 4;
      px[o] = Math.round(r / hits); px[o + 1] = Math.round(g / hits); px[o + 2] = Math.round(b / hits);
      px[o + 3] = Math.round((255 * hits) / (SS * SS));
    }
  }
  return px;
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
function png(px) {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(N, 0); ihdr.writeUInt32BE(N, 4); ihdr[8] = 8; ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr), chunk("IDAT", deflateSync(px)), chunk("IEND", Buffer.alloc(0)),
  ]);
}

mkdirSync(outDir, { recursive: true });
for (const [name, shape] of Object.entries(shapes).filter(([n]) => n === "error")) {
  const file = `${outDir}/tray-${name}.png`;
  writeFileSync(file, png(render(shape)));
  console.log(`wrote ${file}`);
}
