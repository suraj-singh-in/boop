import { forwardRef, useId, type ButtonHTMLAttributes } from "react";
import { cx } from "./cx";
import { FOCUS_RING } from "./fieldStyles";

export interface SwitchProps extends Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  "role" | "onChange" | "children" | "id"
> {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  label: string;
  description?: string;
  /** Keep the label for screen readers only. */
  hideLabel?: boolean;
}

/** className applies to the outer wrapper; other props go to the switch button. */
export const Switch = forwardRef<HTMLButtonElement, SwitchProps>(function Switch(
  {
    checked,
    onCheckedChange,
    label,
    description,
    hideLabel,
    className,
    disabled,
    onClick,
    ...rest
  },
  ref,
) {
  const id = useId();
  const labelId = `${id}-label`;
  const descId = `${id}-desc`;
  return (
    <div className={cx("flex items-start gap-3", className)}>
      <button
        ref={ref}
        type="button"
        role="switch"
        aria-checked={checked}
        aria-labelledby={labelId}
        aria-describedby={description ? descId : undefined}
        disabled={disabled}
        onClick={(e) => {
          onClick?.(e);
          if (!e.defaultPrevented) onCheckedChange(!checked);
        }}
        className={cx(
          "relative mt-0.5 inline-flex h-5 w-9 shrink-0 items-center rounded-pill transition-colors",
          "disabled:cursor-not-allowed disabled:opacity-50",
          FOCUS_RING,
          checked ? "bg-primary" : "bg-border-strong",
        )}
        {...rest}
      >
        <span
          aria-hidden="true"
          className={cx(
            "inline-block h-4 w-4 rounded-pill bg-surface shadow-card transition-transform",
            checked ? "translate-x-[18px]" : "translate-x-0.5",
          )}
        />
      </button>
      <div className="flex flex-col">
        <span
          id={labelId}
          className={cx(
            "text-base text-text",
            disabled && "text-text-disabled",
            hideLabel && "sr-only",
          )}
        >
          {label}
        </span>
        {description && (
          <span id={descId} className="text-sm text-text-muted">
            {description}
          </span>
        )}
      </div>
    </div>
  );
});
