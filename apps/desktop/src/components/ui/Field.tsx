import { useId, type ReactNode } from "react";
import { cx } from "./cx";
import type { FieldA11y } from "./fieldStyles";

interface FieldProps {
  label: string;
  hint?: string | undefined;
  error?: string | undefined;
  className?: string | undefined;
  /** Keep the label for screen readers only (a row title already names the control). */
  hideLabel?: boolean | undefined;
  /** Receives the id / aria wiring to spread on the control. */
  children: (a11y: FieldA11y) => ReactNode;
}

/** Label + control + hint/error wrapper shared by Input, PasswordInput and Select. */
export function Field({ label, hint, error, className, hideLabel, children }: FieldProps) {
  const id = useId();
  const hintId = `${id}-hint`;
  const errorId = `${id}-error`;
  const describedBy = [error ? errorId : null, hint ? hintId : null].filter(Boolean).join(" ");
  const a11y: FieldA11y = { id };
  if (error) a11y["aria-invalid"] = true;
  if (describedBy) a11y["aria-describedby"] = describedBy;
  return (
    <div className={cx("flex flex-col gap-1.5", className)}>
      <label htmlFor={id} className={cx("text-sm font-medium text-text", hideLabel && "sr-only")}>
        {label}
      </label>
      {children(a11y)}
      {error && (
        <p id={errorId} className="text-sm text-danger">
          {error}
        </p>
      )}
      {hint && (
        <p id={hintId} className="text-sm text-text-muted">
          {hint}
        </p>
      )}
    </div>
  );
}
