import type { ReactNode } from "react";
import { cx } from "./cx";

export interface ChipProps {
  children: ReactNode;
  icon?: ReactNode;
  selected?: boolean;
  /** When set the chip renders as a toggle button with aria-pressed. */
  onClick?: () => void;
  className?: string;
}

/** Small pill for stats and filters. */
export function Chip({ children, icon, selected = false, onClick, className }: ChipProps) {
  const cls = cx(
    "inline-flex items-center gap-1 rounded-pill border px-3 py-1 text-xs",
    selected
      ? "border-primary bg-selected font-medium text-text"
      : "border-border bg-surface text-text-secondary",
    onClick &&
      "cursor-pointer hover:bg-surface-muted focus-visible:outline-2 focus-visible:outline-primary",
    className,
  );
  const content = (
    <>
      {icon != null && (
        <span aria-hidden="true" className="inline-flex h-3.5 w-3.5 items-center">
          {icon}
        </span>
      )}
      {children}
    </>
  );
  if (onClick) {
    return (
      <button type="button" aria-pressed={selected} onClick={onClick} className={`press ${cls}`}>
        {content}
      </button>
    );
  }
  return (
    <span data-selected={selected} className={cls}>
      {content}
    </span>
  );
}
