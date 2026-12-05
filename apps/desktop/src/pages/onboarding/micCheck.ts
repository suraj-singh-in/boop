import { levelFromRms } from "@/components/levelScale";

export const MIC_TEST_MS = 3000;

/** Perceptual level (0..1) that counts as "we heard you" (about -42 dBFS). */
export const HEARD_LEVEL = 0.3;
/** Peak at which the input is clipping. */
export const LOUD_PEAK = 0.98;

export type MicVerdict = "heard" | "silent" | "too_loud";

/** Result of a 3 s check from the loudest rms and peak seen during it. */
export function micVerdict(maxRms: number, maxPeak: number): MicVerdict {
  if (Number.isFinite(maxPeak) && maxPeak >= LOUD_PEAK) return "too_loud";
  return levelFromRms(maxRms) >= HEARD_LEVEL ? "heard" : "silent";
}
