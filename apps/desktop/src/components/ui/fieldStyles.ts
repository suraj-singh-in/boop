export const FOCUS_RING =
  "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary";

export const CONTROL_BASE =
  "w-full rounded-nav border bg-surface px-3 py-2 text-base text-text placeholder:text-text-muted " +
  "disabled:cursor-not-allowed disabled:bg-surface-muted disabled:text-text-disabled " +
  FOCUS_RING;

export function controlBorder(hasError: boolean): string {
  return hasError ? "border-danger" : "border-border-strong";
}

export interface FieldA11y {
  id: string;
  "aria-invalid"?: true;
  "aria-describedby"?: string;
}
