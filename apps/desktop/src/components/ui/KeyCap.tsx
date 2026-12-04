import type { ReactNode } from "react";
import { cx } from "./cx";

export interface KeyCapProps {
  children: ReactNode;
  className?: string;
}

/** A single keyboard key, drawn as a chip. */
export function KeyCap({ children, className }: KeyCapProps) {
  return (
    <kbd
      className={cx(
        "inline-flex min-w-6 items-center justify-center rounded-sm border border-b-2 border-border-strong",
        "bg-surface-muted px-1.5 font-mono text-xs text-text",
        className,
      )}
    >
      {children}
    </kbd>
  );
}
