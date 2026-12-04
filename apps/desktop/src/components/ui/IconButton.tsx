import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";
import { cx } from "./cx";
import { FOCUS_RING } from "./fieldStyles";

export interface IconButtonProps extends Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  "aria-label" | "title" | "children"
> {
  /** Accessible name; also shown as the native tooltip. */
  label: string;
  icon: ReactNode;
  variant?: "ghost" | "secondary";
  size?: "sm" | "md";
}

const VARIANT = {
  ghost: "text-icon hover:bg-selected",
  secondary: "border border-border bg-surface text-icon hover:bg-surface-muted",
} as const;

const SIZE = { sm: "h-8 w-8", md: "h-10 w-10" } as const;

export const IconButton = forwardRef<HTMLButtonElement, IconButtonProps>(function IconButton(
  { label, icon, variant = "ghost", size = "md", className, type, ...rest },
  ref,
) {
  return (
    <button
      ref={ref}
      type={type ?? "button"}
      aria-label={label}
      title={label}
      className={cx(
        "inline-flex shrink-0 items-center justify-center rounded-nav transition-colors",
        "disabled:cursor-not-allowed disabled:text-text-disabled disabled:hover:bg-transparent",
        FOCUS_RING,
        SIZE[size],
        VARIANT[variant],
        className,
      )}
      {...rest}
    >
      <span aria-hidden="true" className="inline-flex">
        {icon}
      </span>
    </button>
  );
});
