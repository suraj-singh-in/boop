import { levelFromRms } from "./levelScale";

export interface LevelMeterProps {
  /** Linear RMS 0..1 (from the `audio_level` event). */
  rms: number;
  /** Linear peak 0..1. */
  peak: number;
  /** Number of bars, default 12. */
  bars?: number;
  /** Static rendering for prefers-reduced-motion (no transitions). */
  reducedMotion?: boolean;
  /** Accessible name, default "Microphone level". */
  label?: string;
}

const CLIP_PEAK = 0.98;

/** Horizontal bar meter for the microphone test. */
export function LevelMeter({
  rms,
  peak,
  bars = 12,
  reducedMotion = false,
  label = "Microphone level",
}: LevelMeterProps) {
  const count = Math.max(1, Math.floor(bars));
  const level = levelFromRms(rms);
  const peakLevel = levelFromRms(peak);
  const clipping = Number.isFinite(peak) && peak >= CLIP_PEAK;
  const litCount = Array.from({ length: count }, (_, i) => level >= (i + 1) / count).filter(
    Boolean,
  ).length;
  const peakIndex =
    Array.from({ length: count }, (_, i) => peakLevel >= (i + 1) / count).filter(Boolean).length -
    1;
  const transition = reducedMotion ? "" : "transition-[height,background-color] duration-100";

  return (
    <div
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(level * 100)}
      className="flex h-8 items-end gap-1"
    >
      {Array.from({ length: count }, (_, i) => {
        const lit = i < litCount;
        const isClip = clipping && lit && i === litCount - 1;
        const isPeak = i === peakIndex;
        const color = isClip ? "bg-danger" : lit ? "bg-primary" : "bg-border";
        return (
          <span
            key={i}
            aria-hidden="true"
            data-lit={lit ? "true" : "false"}
            data-peak={isPeak ? "true" : undefined}
            className={`w-2 rounded-sm ${color} ${transition} ${isPeak ? "opacity-80 ring-1 ring-primary/40" : ""}`}
            style={{ height: `${Math.round(40 + (60 * (i + 1)) / count)}%` }}
          />
        );
      })}
      {clipping && <span className="sr-only">Input is too loud</span>}
    </div>
  );
}
