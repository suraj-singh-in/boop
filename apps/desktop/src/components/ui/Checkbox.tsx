import { forwardRef, useId, type InputHTMLAttributes } from "react";
import { cx } from "./cx";
import { FOCUS_RING } from "./fieldStyles";

export interface CheckboxProps extends Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "type" | "id" | "children"
> {
  label: string;
  description?: string;
  /** Class for the outer wrapper (className goes to the input). */
  wrapperClassName?: string;
}

export const Checkbox = forwardRef<HTMLInputElement, CheckboxProps>(function Checkbox(
  { label, description, className, wrapperClassName, ...rest },
  ref,
) {
  const id = useId();
  const descId = `${id}-desc`;
  return (
    <div className={cx("flex items-start gap-3", wrapperClassName)}>
      <input
        ref={ref}
        id={id}
        type="checkbox"
        aria-describedby={description ? descId : undefined}
        className={cx(
          "mt-0.5 h-4 w-4 shrink-0 accent-primary disabled:cursor-not-allowed",
          FOCUS_RING,
          className,
        )}
        {...rest}
      />
      <div className="flex flex-col">
        <label
          htmlFor={id}
          className={cx(
            "text-base text-text",
            rest.disabled && "cursor-not-allowed text-text-disabled",
          )}
        >
          {label}
        </label>
        {description && (
          <span id={descId} className="text-sm text-text-muted">
            {description}
          </span>
        )}
      </div>
    </div>
  );
});
