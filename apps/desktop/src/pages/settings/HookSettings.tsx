import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Button } from "@/components/ui/Button";
import { Switch } from "@/components/ui/Switch";
import type { HookSettings as Hook } from "@/lib/ipc/generated/HookSettings";

export interface HookSettingsProps {
  hook: Hook;
  disabled?: boolean;
  onChange: (hook: Hook) => void;
}

/** Settings › General › Post-processing program (T-114). Off unless the user turns it on. */
export function HookSettings({ hook, disabled, onChange }: HookSettingsProps) {
  const [problem, setProblem] = useState<string | null>(null);

  const choose = async () => {
    setProblem(null);
    try {
      const picked = await open({
        multiple: false,
        directory: false,
        defaultPath: hook.path || undefined,
        // Programs run without a shell, so scripts (.bat, .ps1) cannot be used.
        filters: [{ name: "Program", extensions: ["exe"] }],
      });
      if (typeof picked === "string" && picked !== "") onChange({ ...hook, path: picked });
    } catch {
      setProblem("Could not open the file picker.");
    }
  };

  return (
    <section
      aria-labelledby="hook-title"
      className="mt-8 rounded-md border border-border px-4 py-3"
    >
      <h2 id="hook-title" className="text-lg font-semibold text-text">
        Post-processing program
      </h2>
      <p className="mt-1 text-sm text-text-muted">
        Advanced. SayAI runs this program with your text after every dictation. Only use a program
        you trust.
      </p>
      <div className="flex flex-wrap items-center justify-between gap-4 py-4">
        <p className="font-medium text-text">Run my post-processing program</p>
        <Switch
          label="Run my post-processing program"
          hideLabel
          checked={hook.enabled}
          disabled={disabled}
          onCheckedChange={(enabled) => {
            if (enabled && !hook.path) {
              setProblem("Choose a program first.");
              return;
            }
            setProblem(null);
            onChange({ ...hook, enabled });
          }}
        />
      </div>
      <div className="flex flex-col gap-1">
        <span className="text-sm font-medium text-text">Program</span>
        <div className="flex items-center gap-2">
          <code
            data-testid="hook-path"
            title={hook.path}
            className="min-w-0 flex-1 truncate rounded-nav border border-border bg-surface-muted px-3 py-2 font-mono text-sm text-text"
          >
            {hook.path || "No program chosen"}
          </code>
          <Button
            variant="secondary"
            size="sm"
            disabled={disabled}
            aria-label="Choose program"
            onClick={() => void choose()}
          >
            Choose…
          </Button>
        </div>
        {problem ? (
          <p role="alert" className="text-sm text-danger">
            {problem}
          </p>
        ) : (
          <p className="text-sm text-text-muted">
            An .exe file. It gets your text on stdin and must print the new text. It has 10 seconds;
            if it fails, your original text is used. It runs on this computer, even in Local-only.
          </p>
        )}
      </div>
    </section>
  );
}
