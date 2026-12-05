import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleCheck } from "lucide-react";
import { useNavigate } from "react-router";
import { useT } from "@/i18n";
import { Button } from "@/components/ui/Button";
import { HotkeyRecorder } from "@/components/ui/HotkeyRecorder";
import { KeyCombo } from "@/components/ui/KeyCombo";
import { Skeleton } from "@/components/ui/Skeleton";
import { getSettings, updateSettings } from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import { onEvent } from "@/lib/ipc/events";
import { OnboardingStep } from "./OnboardingStep";
import { hotkeyInstruction } from "./tryText";
import { SETTINGS_QUERY_KEY } from "@/app/queryKeys";

/** S5 — try the hotkey; the text lands here because SayAI's own window has focus (P0-10). */
export function TryPage() {
  const navigate = useNavigate();
  const t = useT();
  const queryClient = useQueryClient();
  const settings = useQuery({ queryKey: SETTINGS_QUERY_KEY, queryFn: getSettings });
  const [result, setResult] = useState("");

  useEffect(() => {
    const off = onEvent("transcript_completed", (t) => setResult(t.displayText));
    return () => void off.then((f) => f()).catch(() => undefined);
  }, []);

  const save = useMutation({
    mutationFn: (next: AppSettings) => updateSettings(next),
    onSuccess: (saved) => queryClient.setQueryData(SETTINGS_QUERY_KEY, saved),
  });

  const s = settings.data;
  const finish = () => {
    if (!s) {
      void navigate("/");
      return;
    }
    save.mutate(
      { ...s, ui: { ...s.ui, onboardingCompleted: true } },
      { onSuccess: () => void navigate("/") },
    );
  };

  const done = result.trim() !== "";

  return (
    <OnboardingStep
      step={5}
      title={t("onboarding.try.title")}
      description={t("onboarding.try.description")}
      footer={
        <>
          <Button variant="ghost" onClick={() => void navigate("/onboarding/model")}>
            {t("onboarding.back")}
          </Button>
          <Button loading={save.isPending} onClick={finish}>
            {t(done ? "onboarding.try.finish" : "onboarding.try.finishWithout")}
          </Button>
        </>
      }
    >
      {!s ? (
        settings.isError ? (
          <p role="alert" className="text-sm text-danger">
            {errorMessage(settings.error)}
          </p>
        ) : (
          <Skeleton height={120} />
        )
      ) : (
        <div className="flex flex-col gap-5">
          <div className="flex flex-col items-center gap-3 rounded-card border border-border bg-surface-muted p-6">
            <KeyCombo
              value={s.hotkeys.dictate}
              className="text-2xl [&_kbd]:px-4 [&_kbd]:py-2 [&_kbd]:text-lg"
            />
            <p className="text-center text-base text-text">{hotkeyInstruction(s.hotkeys)}</p>
          </div>

          <div className="flex flex-col gap-1">
            <label htmlFor="try-result" className="text-sm font-medium text-text">
              What SayAI heard
            </label>
            <textarea
              id="try-result"
              readOnly
              value={result}
              placeholder="Your words will appear here."
              rows={3}
              className="w-full resize-none rounded-nav border border-border-strong bg-surface px-3 py-2 text-base text-text placeholder:text-text-muted"
            />
            {done && (
              <p role="status" className="flex items-center gap-2 text-sm text-success">
                <CircleCheck aria-hidden="true" className="h-4 w-4" />
                You're set. Use it in any app.
              </p>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-sm">
            <HotkeyRecorder
              label="Dictation hotkey"
              value={s.hotkeys.dictate}
              onChange={(dictate) => save.mutate({ ...s, hotkeys: { ...s.hotkeys, dictate } })}
              checkConflict={(v) =>
                v === s.hotkeys.note ? "Already used for notes. Pick another shortcut." : null
              }
            />
            <Button
              variant="ghost"
              size="sm"
              disabled={save.isPending}
              onClick={() =>
                save.mutate({
                  ...s,
                  hotkeys: { ...s.hotkeys, mode: s.hotkeys.mode === "hold" ? "toggle" : "hold" },
                })
              }
            >
              {s.hotkeys.mode === "hold" ? "Switch to press-to-start" : "Switch to hold-to-talk"}
            </Button>
          </div>
          <p className="text-xs text-text-muted">
            Hold-to-talk records while the key is down. Press-to-start records until you press the
            key again, useful for longer dictation.
          </p>
          {save.isError && (
            <p role="alert" className="text-sm text-danger">
              {errorMessage(save.error)}
            </p>
          )}
        </div>
      )}
    </OnboardingStep>
  );
}
