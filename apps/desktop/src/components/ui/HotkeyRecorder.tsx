import { useRef, useState, type KeyboardEvent } from "react";
import { useT } from "@/i18n";
import { Button } from "./Button";
import { cx } from "./cx";
import { FOCUS_RING } from "./fieldStyles";
import { hotkeyFromKeyboardEvent, keyDisplayName } from "./hotkeyFormat";

/** "Ctrl+Alt+N" → "Ctrl + Alt + N". */
function hotkeyText(value: string): string {
  return value
    .split("+")
    .filter((tok) => tok !== "")
    .map(keyDisplayName)
    .join(" + ");
}

export interface HotkeyRecorderProps {
  /** Current hotkey setting, e.g. `CapsLock` or `Ctrl+Shift+Space`. */
  value: string;
  onChange: (value: string) => void;
  /** Returns a conflict message (e.g. "Already used for Notes") or null when free. */
  checkConflict?: (value: string) => string | null;
  label: string;
  disabled?: boolean;
}

/**
 * Shows a hotkey and lets the user record a new one. A lone modifier or Caps Lock is
 * committed on release (hold-to-talk keys); a chord is committed on keydown. Esc cancels.
 */
export function HotkeyRecorder({
  value,
  onChange,
  checkConflict,
  label,
  disabled = false,
}: HotkeyRecorderProps) {
  const t = useT();
  const [recording, setRecording] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const pendingHold = useRef<string | null>(null);
  const messageId = `${label.replace(/\s+/g, "-").toLowerCase()}-hotkey-msg`;

  const stop = () => {
    pendingHold.current = null;
    setRecording(false);
  };

  const commit = (next: string) => {
    pendingHold.current = null;
    const conflict = checkConflict?.(next) ?? null;
    if (conflict) {
      setMessage(conflict);
      return;
    }
    setMessage(null);
    setRecording(false);
    onChange(next);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    e.preventDefault();
    if (e.key === "Escape" && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
      setMessage(null);
      stop();
      return;
    }
    const result = hotkeyFromKeyboardEvent(e);
    if (result === null) {
      pendingHold.current = null;
      return;
    }
    if ("holdKey" in result) {
      pendingHold.current = result.holdKey;
      return;
    }
    pendingHold.current = null;
    if ("error" in result) setMessage(result.error);
    else commit(result.value);
  };

  const onKeyUp = (e: KeyboardEvent<HTMLDivElement>) => {
    e.preventDefault();
    const hold = pendingHold.current;
    if (hold) commit(hold);
  };

  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center gap-3">
        {recording ? (
          <div
            role="textbox"
            tabIndex={0}
            aria-label={t("components.hotkeyRecording", { label })}
            aria-describedby={message ? messageId : undefined}
            ref={(el) => el?.focus()}
            onKeyDown={onKeyDown}
            onKeyUp={onKeyUp}
            onBlur={stop}
            className={cx(
              "min-w-40 rounded-nav border border-primary bg-surface px-3 py-1.5 text-sm text-text-muted",
              FOCUS_RING,
            )}
          >
            {t("components.pressKeys")}
          </div>
        ) : (
          <Button
            variant="strong"
            size="sm"
            disabled={disabled}
            aria-label={t("components.changeLabel", { label })}
            data-testid="hotkey-value"
            onClick={() => {
              setMessage(null);
              setRecording(true);
            }}
          >
            {hotkeyText(value)}
          </Button>
        )}
      </div>
      {message && (
        <p id={messageId} role="alert" className="text-sm text-danger">
          {message}
        </p>
      )}
    </div>
  );
}
