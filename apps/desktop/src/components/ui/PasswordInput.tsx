import { forwardRef, useState, type InputHTMLAttributes } from "react";
import { Eye, EyeOff } from "lucide-react";
import { cx } from "./cx";
import { Field } from "./Field";
import { CONTROL_BASE, FOCUS_RING, controlBorder } from "./fieldStyles";

export interface PasswordInputProps extends Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "id" | "type" | "autoComplete" | "spellCheck"
> {
  label: string;
  hint?: string;
  error?: string;
  wrapperClassName?: string;
}

/** Secret field (API keys). The value is only ever held by the DOM input / caller. */
export const PasswordInput = forwardRef<HTMLInputElement, PasswordInputProps>(
  function PasswordInput(
    { label, hint, error, className, wrapperClassName, disabled, ...rest },
    ref,
  ) {
    const [shown, setShown] = useState(false);
    return (
      <Field label={label} hint={hint} error={error} className={wrapperClassName}>
        {(a11y) => (
          <div className="relative">
            <input
              ref={ref}
              {...a11y}
              type={shown ? "text" : "password"}
              autoComplete="off"
              spellCheck={false}
              disabled={disabled}
              className={cx(
                CONTROL_BASE,
                controlBorder(Boolean(error)),
                "pr-10 font-mono",
                className,
              )}
              {...rest}
            />
            <button
              type="button"
              aria-label={shown ? "Hide key" : "Show key"}
              aria-pressed={shown}
              disabled={disabled}
              onClick={() => setShown((s) => !s)}
              className={cx(
                "absolute inset-y-0 right-1 my-auto inline-flex h-8 w-8 items-center justify-center rounded-sm text-icon hover:bg-selected",
                "disabled:cursor-not-allowed disabled:text-text-disabled disabled:hover:bg-transparent",
                FOCUS_RING,
              )}
            >
              {shown ? (
                <EyeOff aria-hidden="true" className="h-4 w-4" />
              ) : (
                <Eye aria-hidden="true" className="h-4 w-4" />
              )}
            </button>
          </div>
        )}
      </Field>
    );
  },
);
