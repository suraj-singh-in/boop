import type { ReactNode } from "react";
import { cx } from "./cx";

export interface CardProps {
  title?: ReactNode;
  description?: ReactNode;
  actions?: ReactNode;
  variant?: "default" | "highlight";
  className?: string;
  children?: ReactNode;
}

/** Surface container: 12 px radius, 24 px padding, 1 px border (UI_SPEC §4). */
export function Card({
  title,
  description,
  actions,
  variant = "default",
  className,
  children,
}: CardProps) {
  const hasHeader = title != null || description != null || actions != null;
  return (
    <section
      data-variant={variant}
      className={cx(
        "flex flex-col gap-6 rounded-card border p-6 shadow-card",
        variant === "highlight"
          ? "border-highlight-border bg-highlight"
          : "border-border bg-surface",
        className,
      )}
    >
      {hasHeader && (
        <header className="flex items-start justify-between gap-4">
          <div className="min-w-0">
            {title != null && <h3 className="text-lg font-semibold text-text">{title}</h3>}
            {description != null && <p className="mt-1 text-sm text-text-muted">{description}</p>}
          </div>
          {actions != null && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
        </header>
      )}
      {children}
    </section>
  );
}
