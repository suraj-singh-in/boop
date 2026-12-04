import { forwardRef, type InputHTMLAttributes } from "react";
import { cx } from "./cx";
import { Field } from "./Field";
import { CONTROL_BASE, controlBorder } from "./fieldStyles";

export interface InputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "id"> {
  label: string;
  hint?: string;
  error?: string;
  /** Monospace text for paths and model ids. */
  mono?: boolean;
  /** Class for the outer wrapper (className goes to the input). */
  wrapperClassName?: string;
}

export const Input = forwardRef<HTMLInputElement, InputProps>(function Input(
  { label, hint, error, mono, className, wrapperClassName, ...rest },
  ref,
) {
  return (
    <Field label={label} hint={hint} error={error} className={wrapperClassName}>
      {(a11y) => (
        <input
          ref={ref}
          {...a11y}
          className={cx(
            CONTROL_BASE,
            controlBorder(Boolean(error)),
            mono && "font-mono",
            className,
          )}
          {...rest}
        />
      )}
    </Field>
  );
});
