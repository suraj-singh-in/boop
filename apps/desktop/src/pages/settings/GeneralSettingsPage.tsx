import { CircleAlert } from "lucide-react";
import { PageHeader } from "@/components/PageHeader";
import { toast } from "@/components/toast/toastStore";
import { Button } from "@/components/ui/Button";
import { EmptyState } from "@/components/ui/EmptyState";
import { HotkeyRecorder } from "@/components/ui/HotkeyRecorder";
import { Select } from "@/components/ui/Select";
import { Skeleton } from "@/components/ui/Skeleton";
import { Switch } from "@/components/ui/Switch";
import { useAppStore } from "@/app/store";
import { errorMessage } from "@/lib/ipc/errors";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import type { HotkeyMode } from "@/lib/ipc/generated/HotkeyMode";
import type { Theme } from "@/lib/ipc/generated/Theme";
import { LANGUAGES, hotkeyConflict, noteHotkeyProblem } from "./generalSettings";
import { SettingsTabs } from "./SettingsTabs";
import { useSettings } from "./useSettings";

function Row({
  title,
  hint,
  children,
}: {
  title: string;
  hint?: string;
  children: React.ReactNode;
}) {
  return (
    <div className="flex flex-wrap items-start justify-between gap-4 border-b border-border py-4 last:border-b-0">
      <div className="min-w-48 flex-1">
        <p className="font-medium text-text">{title}</p>
        {hint && <p className="text-sm text-text-muted">{hint}</p>}
      </div>
      <div className="flex flex-col items-end gap-1">{children}</div>
    </div>
  );
}

/** S12 — hotkeys, mode, language, start-up, window and theme (P0-19). */
export function GeneralSettingsPage() {
  const { query, save } = useSettings();
  const setTheme = useAppStore((s) => s.setTheme);

  const update = (patch: (s: AppSettings) => AppSettings, done?: string) => {
    if (!query.data) return;
    save.mutate(patch(query.data), {
      onSuccess: () => done && toast.success(done),
      onError: (e) => toast.error(errorMessage(e)),
    });
  };

  let body;
  if (query.isPending) {
    body = <Skeleton height={320} />;
  } else if (query.isError) {
    body = (
      <EmptyState
        icon={<CircleAlert />}
        title="Couldn't load settings"
        description={errorMessage(query.error)}
        action={
          <Button variant="secondary" onClick={() => void query.refetch()}>
            Try again
          </Button>
        }
      />
    );
  } else {
    const s = query.data;
    body = (
      <div>
        <Row title="Dictation hotkey" hint="Speak into whatever app has the cursor.">
          <HotkeyRecorder
            label="Dictation hotkey"
            value={s.hotkeys.dictate}
            disabled={save.isPending}
            checkConflict={(v) => hotkeyConflict(v, s.hotkeys.note)}
            onChange={(dictate) =>
              update((x) => ({ ...x, hotkeys: { ...x.hotkeys, dictate } }), "Hotkey saved.")
            }
          />
        </Row>
        <Row title="Notes hotkey" hint="Starts and stops a note from any app. Optional.">
          {s.hotkeys.note ? (
            <>
              <HotkeyRecorder
                label="Notes hotkey"
                value={s.hotkeys.note}
                disabled={save.isPending}
                checkConflict={(v) => noteHotkeyProblem(v, s.hotkeys.dictate)}
                onChange={(note) =>
                  update((x) => ({ ...x, hotkeys: { ...x.hotkeys, note } }), "Hotkey saved.")
                }
              />
              <Button
                variant="ghost"
                size="sm"
                aria-label="Remove Notes hotkey"
                onClick={() =>
                  update(
                    (x) => ({ ...x, hotkeys: { ...x.hotkeys, note: undefined } }),
                    "Notes hotkey removed.",
                  )
                }
              >
                Remove
              </Button>
            </>
          ) : (
            <Button
              variant="secondary"
              size="sm"
              disabled={save.isPending}
              onClick={() =>
                update(
                  (x) => ({ ...x, hotkeys: { ...x.hotkeys, note: "Ctrl+Alt+N" } }),
                  "Notes hotkey: Ctrl+Alt+N.",
                )
              }
            >
              Use Ctrl+Alt+N
            </Button>
          )}
        </Row>
        <Row
          title="How the hotkey works"
          hint="Hold-to-talk records while the key is down. Press-to-start records until you press it again."
        >
          <Select
            label="Hotkey mode"
            hideLabel
            value={s.hotkeys.mode}
            onChange={(e) =>
              update((x) => ({
                ...x,
                hotkeys: { ...x.hotkeys, mode: e.target.value as HotkeyMode },
              }))
            }
            options={[
              { value: "hold", label: "Hold to talk" },
              { value: "toggle", label: "Press to start and stop" },
            ]}
          />
        </Row>
        <Row title="Language" hint="The language you speak. English-only models ignore this.">
          <Select
            label="Spoken language"
            hideLabel
            value={s.language}
            onChange={(e) => update((x) => ({ ...x, language: e.target.value }))}
            options={LANGUAGES}
          />
        </Row>
        <Row title="Launch at login" hint="Start SayAI in the tray when you sign in to Windows.">
          <Switch
            label="Launch at login"
            hideLabel
            checked={s.ui.launchAtLogin}
            disabled={save.isPending}
            onCheckedChange={(launchAtLogin) =>
              update((x) => ({ ...x, ui: { ...x.ui, launchAtLogin } }))
            }
          />
        </Row>
        <Row
          title="Close to tray"
          hint="Closing the window keeps SayAI running so the hotkey still works. Turn off to quit instead."
        >
          <Switch
            label="Close to tray"
            hideLabel
            checked={s.ui.closeToTray}
            disabled={save.isPending}
            onCheckedChange={(closeToTray) =>
              update((x) => ({ ...x, ui: { ...x.ui, closeToTray } }))
            }
          />
        </Row>
        <Row title="Theme">
          <Select
            label="Theme"
            hideLabel
            value={s.ui.theme}
            onChange={(e) => {
              const theme = e.target.value as Theme;
              setTheme(theme);
              update((x) => ({ ...x, ui: { ...x.ui, theme } }));
            }}
            options={[
              { value: "system", label: "Same as Windows" },
              { value: "light", label: "Light" },
              { value: "dark", label: "Dark" },
            ]}
          />
        </Row>
      </div>
    );
  }

  return (
    <>
      <SettingsTabs />
      <PageHeader title="General" description="Hotkey, language and theme." />
      {body}
    </>
  );
}
