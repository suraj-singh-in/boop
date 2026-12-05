import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { useT } from "@/i18n";
import { Button } from "./Button";
import { cx } from "./cx";

export interface PathFieldProps {
  label: string;
  value: string;
  /** Called with the chosen folder; not called when the dialog is cancelled. */
  onChange: (path: string) => void;
  /** Extra line under the path, e.g. free space. */
  hint?: string;
  error?: string;
  disabled?: boolean;
}

/** A folder path in mono font with a "Change…" button that opens the native picker. */
export function PathField({ label, value, onChange, hint, error, disabled }: PathFieldProps) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  const [pickError, setPickError] = useState<string | null>(null);

  const choose = async () => {
    setBusy(true);
    setPickError(null);
    try {
      const picked = await open({
        directory: true,
        multiple: false,
        defaultPath: value || undefined,
      });
      if (typeof picked === "string" && picked !== "") onChange(picked);
    } catch {
      setPickError(t("components.pickerError"));
    } finally {
      setBusy(false);
    }
  };

  const shownError = error ?? pickError;
  return (
    <div className="flex flex-col gap-1">
      <span className="text-sm font-medium text-text">{label}</span>
      <div className="flex items-center gap-2">
        <code
          data-testid="path-value"
          title={value}
          className={cx(
            "min-w-0 flex-1 truncate rounded-nav border bg-surface-muted px-3 py-2 font-mono text-sm text-text",
            shownError ? "border-danger" : "border-border",
          )}
        >
          {value || t("components.noFolder")}
        </code>
        <Button
          variant="secondary"
          size="sm"
          loading={busy}
          disabled={disabled}
          aria-label={t("components.changeLabel", { label })}
          onClick={() => void choose()}
        >
          {t("components.changeEllipsis")}
        </Button>
      </div>
      {hint && !shownError && <p className="text-sm text-text-muted">{hint}</p>}
      {shownError && (
        <p role="alert" className="text-sm text-danger">
          {shownError}
        </p>
      )}
    </div>
  );
}
