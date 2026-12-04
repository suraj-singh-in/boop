import { cx } from "./cx";

export interface SkeletonProps {
  width?: number | string;
  height?: number | string;
  className?: string;
}

/** Decorative loading placeholder. Pair with a labelled live region where needed. */
export function Skeleton({ width, height = 16, className }: SkeletonProps) {
  return (
    <div
      aria-hidden="true"
      data-skeleton="true"
      style={{ width, height }}
      className={cx(
        "animate-pulse rounded-sm bg-surface-muted",
        width === undefined && "w-full",
        className,
      )}
    />
  );
}
