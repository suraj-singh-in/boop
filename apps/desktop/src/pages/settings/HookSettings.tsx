import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Button } from "@/components/ui/Button";
import { Switch } from "@/components/ui/Switch";
import { useT } from "@/i18n";
import type { HookSettings as Hook } from "@/lib/ipc/generated/HookSettings";

export interface HookSettingsProps {
  hook: Hook;
  disabled?: boolean;
  onChange: (hook: Hook) => void;
}

/** Settings › General › Post-processing program (T-114). Off unless the user turns it on. */
export function HookSettings({ hook, disabled, onChange }: HookSettingsProps) {
  const t = useT();
  const [problem, setProblem] = useState<string | null>(null);

  const choose = async () => {
    setProblem(null);
    try {
      const picked = await open({
        multiple: false,
        directory: false,
        defaultPath: hook.path || undefined,
        // Programs run without a shell, so scripts (.bat, .ps1) cannot be used.
        filters: [{ name: t("settings.hook.pickerFilter"), extensions: ["exe"] }],
      });
      if (typeof picked === "string" && picked !== "") onChange({ ...hook, path: picked });
    } catch {
      setProblem(t("settings.hook.pickerError"));
    }
  };

  return (
    <section
      aria-labelledby="hook-title"
      className="mt-8 rounded-md border border-border px-4 py-3"
    >
      <h2 id="hook-title" className="text-lg font-semibold text-text">
        {t("settings.hook.title")}
      </h2>
      <p className="mt-1 text-sm text-text-muted">{t("settings.hook.description")}</p>
      <div className="flex flex-wrap items-center justify-between gap-4 py-4">
        <p className="font-medium text-text">{t("settings.hook.runLabel")}</p>
        <Switch
          label={t("settings.hook.runLabel")}
          hideLabel
          checked={hook.enabled}
          disabled={disabled}
          onCheckedChange={(enabled) => {
            if (enabled && !hook.path) {
              setProblem(t("settings.hook.chooseFirst"));
              return;
            }
            setProblem(null);
            onChange({ ...hook, enabled });
          }}
        />
      </div>
      <div className="flex flex-col gap-1">
        <span className="text-sm font-medium text-text">{t("settings.hook.program")}</span>
        <div className="flex items-center gap-2">
          <code
            data-testid="hook-path"
            title={hook.path}
            className="min-w-0 flex-1 truncate rounded-nav border border-border bg-surface-muted px-3 py-2 font-mono text-sm text-text"
          >
            {hook.path || t("settings.hook.noProgram")}
          </code>
          <Button
            variant="secondary"
            size="sm"
            disabled={disabled}
            aria-label={t("settings.hook.choose")}
            onClick={() => void choose()}
          >
            {t("settings.hook.chooseButton")}
          </Button>
        </div>
        {problem ? (
          <p role="alert" className="text-sm text-danger">
            {problem}
          </p>
        ) : (
          <p className="text-sm text-text-muted">{t("settings.hook.hint")}</p>
        )}
      </div>
    </section>
  );
}
