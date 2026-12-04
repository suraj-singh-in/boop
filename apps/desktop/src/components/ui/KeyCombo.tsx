import { Fragment } from "react";
import { cx } from "./cx";
import { keyDisplayName } from "./hotkeyFormat";
import { KeyCap } from "./KeyCap";

export interface KeyComboProps {
  /** Hotkey setting string such as `Ctrl+Shift+Space` or `CapsLock`. */
  value: string;
  className?: string;
}

/** Renders a hotkey string as key caps joined with "+". */
export function KeyCombo({ value, className }: KeyComboProps) {
  const tokens = value.split("+").filter((t) => t !== "");
  return (
    <span
      role="img"
      aria-label={tokens.map(keyDisplayName).join(" plus ")}
      className={cx("inline-flex items-center gap-1", className)}
    >
      {tokens.map((t, i) => (
        <Fragment key={`${t}-${i}`}>
          {i > 0 && (
            <span aria-hidden="true" className="text-xs text-text-muted">
              +
            </span>
          )}
          <KeyCap>{keyDisplayName(t)}</KeyCap>
        </Fragment>
      ))}
    </span>
  );
}
