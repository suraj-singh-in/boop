/** Map linear RMS (0..1) to a perceptual 0..1 level: -60 dBFS -> 0, 0 dBFS -> 1. */
export function levelFromRms(rms: number): number {
  if (!Number.isFinite(rms) || rms <= 0) return 0;
  const db = 20 * Math.log10(Math.max(rms, 1e-5));
  return Math.min(1, Math.max(0, (db + 60) / 60));
}
