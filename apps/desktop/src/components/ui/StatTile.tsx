import type { ReactNode } from "react";
import { cx } from "./cx";
import { Skeleton } from "./Skeleton";

export interface StatTileProps {
  label: string;
  value: ReactNode;
  sublabel?: string;
  icon?: ReactNode;
  loading?: boolean;
  className?: string;
}

/** A labelled number (or short value) with optional icon and sublabel. */
export function StatTile({
  label,
  value,
  sublabel,
  icon,
  loading = false,
  className,
}: StatTileProps) {
  return (
    <dl
      aria-busy={loading || undefined}
      className={cx("rounded-card border border-border bg-surface p-4", className)}
    >
      <div className="flex items-center justify-between gap-2">
        <dt className="text-sm text-text-muted">{label}</dt>
        {icon && (
          <span aria-hidden="true" className="inline-flex text-icon">
            {icon}
          </span>
        )}
      </div>
      <dd className="mt-1 font-display text-3xl text-text tabular-nums">
        {loading ? <Skeleton width={96} height={32} /> : value}
      </dd>
      {sublabel && !loading && <dd className="mt-0.5 text-sm text-text-muted">{sublabel}</dd>}
    </dl>
  );
}
