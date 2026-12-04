import { cx } from "./cx";

export type WaveformColor = "primary" | "recording" | "muted" | "on-overlay";

export interface WaveformProps {
  /** Audio levels 0..1, most recent last. */
  levels: number[];
  bars?: number;
  /** Render static mid-height bars instead of live levels. */
  reducedMotion?: boolean;
  /** Multiplier for quiet input (speech rms is often 0.02–0.2). */
  gain?: number;
  /** 2 px bars for tight spaces such as the overlay pill. */
  thin?: boolean;
  color?: WaveformColor;
  className?: string;
}

const COLOR: Record<WaveformColor, string> = {
  primary: "bg-primary",
  recording: "bg-recording",
  muted: "bg-text-muted",
  "on-overlay": "bg-on-overlay",
};

const MIN = 0.08;

/** Decorative level meter. */
export function Waveform({
  levels,
  bars = 24,
  reducedMotion = false,
  gain = 1,
  thin = false,
  color = "primary",
  className,
}: WaveformProps) {
  const recent = levels.slice(-bars);
  const padded = [...Array<number>(Math.max(0, bars - recent.length)).fill(0), ...recent];
  return (
    <div
      aria-hidden="true"
      data-waveform="true"
      data-static={reducedMotion || undefined}
      className={cx("flex h-8 items-center gap-0.5", className)}
    >
      {padded.map((raw, i) => {
        const level = reducedMotion
          ? 0.5
          : Math.min(1, Math.max(MIN, Number.isFinite(raw) ? raw * gain : 0));
        return (
          <span
            key={i}
            data-bar="true"
            style={{ transform: `scaleY(${Math.round(level * 100) / 100})` }}
            className={cx(
              "h-full",
              thin ? "w-0.5" : "w-1",
              "rounded-pill",
              COLOR[color],
              !reducedMotion && "transition-transform duration-75 ease-linear",
            )}
          />
        );
      })}
    </div>
  );
}
