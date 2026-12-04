import { forwardRef, type SelectHTMLAttributes } from "react";
import { cx } from "./cx";
import { Field } from "./Field";
import { CONTROL_BASE, controlBorder } from "./fieldStyles";

export interface SelectOption {
  value: string;
  label: string;
  disabled?: boolean;
}

export interface SelectProps extends Omit<
  SelectHTMLAttributes<HTMLSelectElement>,
  "id" | "children"
> {
  label: string;
  options: SelectOption[];
  hint?: string;
  error?: string;
  wrapperClassName?: string;
  hideLabel?: boolean;
}

export const Select = forwardRef<HTMLSelectElement, SelectProps>(function Select(
  { label, options, hint, error, className, wrapperClassName, hideLabel, ...rest },
  ref,
) {
  return (
    <Field
      label={label}
      hint={hint}
      error={error}
      className={wrapperClassName}
      hideLabel={hideLabel}
    >
      {(a11y) => (
        <select
          ref={ref}
          {...a11y}
          className={cx(CONTROL_BASE, controlBorder(Boolean(error)), className)}
          {...rest}
        >
          {options.map((o) => (
            <option key={o.value} value={o.value} disabled={o.disabled}>
              {o.label}
            </option>
          ))}
        </select>
      )}
    </Field>
  );
});
