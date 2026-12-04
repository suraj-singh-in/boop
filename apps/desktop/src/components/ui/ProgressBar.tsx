import { cx } from "./cx";

export interface ProgressBarProps {
  /** 0..100. Omit for an indeterminate bar. */
  value?: number;
  label: string;
  reducedMotion?: boolean;
  className?: string;
}

export function ProgressBar({ value, label, reducedMotion = false, className }: ProgressBarProps) {
  const pct = value === undefined ? 0 : Math.min(100, Math.max(0, value));
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={value === undefined ? undefined : Math.round(pct)}
      className={cx("h-2 w-full overflow-hidden rounded-pill bg-selected", className)}
    >
      {value === undefined ? (
        <div
          data-indeterminate="true"
          className={cx("h-full w-1/3 rounded-pill bg-primary", !reducedMotion && "progress-slide")}
        />
      ) : (
        <div className="h-full rounded-pill bg-primary" style={{ width: `${pct}%` }} />
      )}
    </div>
  );
}
