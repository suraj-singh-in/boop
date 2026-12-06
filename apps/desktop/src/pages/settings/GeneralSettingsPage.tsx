import { CircleAlert } from "lucide-react";
import { useState } from "react";
import { PageHeader } from "@/components/PageHeader";
import { toast } from "@/components/toast/toastStore";
import { Button } from "@/components/ui/Button";
import { EmptyState } from "@/components/ui/EmptyState";
import { HotkeyRecorder } from "@/components/ui/HotkeyRecorder";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { Skeleton } from "@/components/ui/Skeleton";
import { Switch } from "@/components/ui/Switch";
import { useAppStore } from "@/app/store";
import { toLanguage, useLanguage, useT } from "@/i18n";
import { errorMessage } from "@/lib/ipc/errors";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";
import type { HotkeyMode } from "@/lib/ipc/generated/HotkeyMode";
import type { InsertionMethod } from "@/lib/ipc/generated/InsertionMethod";
import type { OverlayPosition } from "@/lib/ipc/generated/OverlayPosition";
import type { Theme } from "@/lib/ipc/generated/Theme";
import {
  languageOptions,
  overlayPositionOptions,
  PASTE_DELAY_RANGE,
  pasteMethodOptions,
  RESTORE_DELAY_RANGE,
  commandHotkeyProblem,
  hotkeyConflict,
  noteHotkeyProblem,
  parseRangedInt,
} from "./generalSettings";
import { HinglishHint } from "@/features/hinglish/HinglishHint";
import { HookSettings } from "./HookSettings";
import { SettingsTabs } from "./SettingsTabs";
import { UpdatesSection } from "./UpdatesSection";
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

/** Whole-number field that only saves values inside `range`; shows the problem inline. */
function RangedNumberInput({
  label,
  hint,
  value,
  range,
  disabled,
  onValid,
}: {
  label: string;
  hint: string;
  value: number;
  range: { min: number; max: number };
  disabled?: boolean;
  onValid: (n: number) => void;
}) {
  const lang = useLanguage();
  const [draft, setDraft] = useState(String(value));
  const [error, setError] = useState<string | undefined>();
  return (
    <Input
      label={label}
      hint={hint}
      type="number"
      inputMode="numeric"
      min={range.min}
      max={range.max}
      value={draft}
      error={error}
      disabled={disabled}
      wrapperClassName="max-w-xs"
      onChange={(e) => {
        setDraft(e.target.value);
        setError(parseRangedInt(e.target.value, range, lang).error);
      }}
      // Save when the user leaves the field, not on every keystroke (typing "900" must
      // not save 9 and 90 on the way).
      onBlur={() => {
        const r = parseRangedInt(draft, range, lang);
        if (r.value !== undefined && r.value !== value) onValid(r.value);
      }}
    />
  );
}

/** S12— hotkeys, mode, language, start-up, window and theme (P0-19). */
export function GeneralSettingsPage() {
  const t = useT();
  const lang = useLanguage();
  const { query, save } = useSettings();
  const setTheme = useAppStore((s) => s.setTheme);
  const setLanguage = useAppStore((s) => s.setLanguage);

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
        title={t("common.settingsLoadError")}
        description={errorMessage(query.error)}
        action={
          <Button variant="secondary" onClick={() => void query.refetch()}>
            {t("common.tryAgain")}
          </Button>
        }
      />
    );
  } else {
    const s = query.data;
    body = (
      <div>
        <Row
          title={t("settings.general.dictationHotkey")}
          hint={t("settings.general.dictationHotkeyHint")}
        >
          <HotkeyRecorder
            label={t("settings.general.dictationHotkey")}
            value={s.hotkeys.dictate}
            disabled={save.isPending}
            checkConflict={(v) => hotkeyConflict(v, s.hotkeys.note, lang)}
            onChange={(dictate) =>
              update(
                (x) => ({ ...x, hotkeys: { ...x.hotkeys, dictate } }),
                t("settings.general.hotkeySaved"),
              )
            }
          />
        </Row>
        <Row title={t("settings.general.notesHotkey")} hint={t("settings.general.notesHotkeyHint")}>
          {s.hotkeys.note ? (
            <>
              <HotkeyRecorder
                label={t("settings.general.notesHotkey")}
                value={s.hotkeys.note}
                disabled={save.isPending}
                checkConflict={(v) => noteHotkeyProblem(v, s.hotkeys.dictate, lang)}
                onChange={(note) =>
                  update(
                    (x) => ({ ...x, hotkeys: { ...x.hotkeys, note } }),
                    t("settings.general.hotkeySaved"),
                  )
                }
              />
              <Button
                variant="ghost"
                size="sm"
                aria-label={t("settings.general.removeNotesHotkey")}
                onClick={() =>
                  update(
                    (x) => ({ ...x, hotkeys: { ...x.hotkeys, note: undefined } }),
                    t("settings.general.notesHotkeyRemoved"),
                  )
                }
              >
                {t("common.remove")}
              </Button>
            </>
          ) : (
            <>
              <span className="text-sm text-text-muted">{t("settings.general.notSet")}</span>
              <Button
                variant="secondary"
                size="sm"
                disabled={save.isPending}
                onClick={() =>
                  update(
                    (x) => ({ ...x, hotkeys: { ...x.hotkeys, note: "Ctrl+Alt+N" } }),
                    t("settings.general.notesDefaultSet"),
                  )
                }
              >
                {t("settings.general.useNotesDefault")}
              </Button>
            </>
          )}
        </Row>
        <Row
          title={t("settings.general.commandHotkey")}
          hint={t("settings.general.commandHotkeyHint")}
        >
          {s.hotkeys.command ? (
            <>
              <HotkeyRecorder
                label={t("settings.general.commandHotkey")}
                value={s.hotkeys.command}
                disabled={save.isPending}
                checkConflict={(v) =>
                  commandHotkeyProblem(v, s.hotkeys.dictate, s.hotkeys.note, lang)
                }
                onChange={(command) =>
                  update(
                    (x) => ({ ...x, hotkeys: { ...x.hotkeys, command } }),
                    t("settings.general.hotkeySaved"),
                  )
                }
              />
              <Button
                variant="secondary"
                size="sm"
                aria-label={t("settings.general.turnOffCommandHotkey")}
                onClick={() =>
                  update(
                    (x) => ({ ...x, hotkeys: { ...x.hotkeys, command: null } }),
                    t("settings.general.commandHotkeyOff"),
                  )
                }
              >
                {t("settings.general.turnOff")}
              </Button>
            </>
          ) : (
            <Button
              variant="secondary"
              size="sm"
              disabled={save.isPending}
              onClick={() =>
                update(
                  (x) => ({ ...x, hotkeys: { ...x.hotkeys, command: "Ctrl" } }),
                  t("settings.general.commandDefaultSet"),
                )
              }
            >
              {t("settings.general.turnOnCommand")}
            </Button>
          )}
        </Row>
        <Row title={t("settings.general.howItWorks")} hint={t("settings.general.howItWorksHint")}>
          <Select
            label={t("settings.general.hotkeyMode")}
            hideLabel
            value={s.hotkeys.mode}
            onChange={(e) =>
              update((x) => ({
                ...x,
                hotkeys: { ...x.hotkeys, mode: e.target.value as HotkeyMode },
              }))
            }
            options={[
              { value: "hold", label: t("settings.general.modeHold") },
              { value: "toggle", label: t("settings.general.modeToggle") },
            ]}
          />
        </Row>
        <Row title={t("settings.general.language")} hint={t("settings.general.languageHint")}>
          <Select
            label={t("settings.general.spokenLanguage")}
            hideLabel
            value={s.language}
            onChange={(e) => update((x) => ({ ...x, language: e.target.value }))}
            options={languageOptions(t)}
          />
        </Row>
        <HinglishHint />
        <Row title={t("settings.general.appLanguage")} hint={t("settings.general.appLanguageHint")}>
          <Select
            label={t("settings.general.appLanguage")}
            hideLabel
            value={toLanguage(s.ui.appLanguage)}
            onChange={(e) => {
              const appLanguage = toLanguage(e.target.value);
              setLanguage(appLanguage);
              update((x) => ({ ...x, ui: { ...x.ui, appLanguage } }));
            }}
            options={[
              { value: "en", label: t("settings.general.appLanguageEnglish") },
              { value: "hi", label: t("settings.general.appLanguageHindi") },
            ]}
          />
        </Row>
        <Row
          title={t("settings.general.launchAtLogin")}
          hint={t("settings.general.launchAtLoginHint")}
        >
          <Switch
            label={t("settings.general.launchAtLogin")}
            hideLabel
            checked={s.ui.launchAtLogin}
            disabled={save.isPending}
            onCheckedChange={(launchAtLogin) =>
              update((x) => ({ ...x, ui: { ...x.ui, launchAtLogin } }))
            }
          />
        </Row>
        <Row title={t("settings.general.closeToTray")} hint={t("settings.general.closeToTrayHint")}>
          <Switch
            label={t("settings.general.closeToTray")}
            hideLabel
            checked={s.ui.closeToTray}
            disabled={save.isPending}
            onCheckedChange={(closeToTray) =>
              update((x) => ({ ...x, ui: { ...x.ui, closeToTray } }))
            }
          />
        </Row>
        <Row
          title={t("settings.general.openNoteWhenDone")}
          hint={t("settings.general.openNoteWhenDoneHint")}
        >
          <Switch
            label={t("settings.general.openNoteWhenDone")}
            hideLabel
            checked={s.ui.openNoteWhenDone}
            disabled={save.isPending}
            onCheckedChange={(openNoteWhenDone) =>
              update((x) => ({ ...x, ui: { ...x.ui, openNoteWhenDone } }))
            }
          />
        </Row>
        <Row title={t("settings.general.theme")}>
          <Select
            label={t("settings.general.theme")}
            hideLabel
            value={s.ui.theme}
            onChange={(e) => {
              const theme = e.target.value as Theme;
              setTheme(theme);
              update((x) => ({ ...x, ui: { ...x.ui, theme } }));
            }}
            options={[
              { value: "system", label: t("settings.general.themeSystem") },
              { value: "light", label: t("settings.general.themeLight") },
              { value: "dark", label: t("settings.general.themeDark") },
            ]}
          />
        </Row>
        <h2 className="mt-8 text-lg font-semibold text-text">{t("settings.general.overlay")}</h2>
        <Row
          title={t("settings.general.overlayPosition")}
          hint={t("settings.general.overlayPositionHint")}
        >
          <Select
            label={t("settings.general.overlayPosition")}
            hideLabel
            value={s.overlay.position}
            hint={
              s.overlay.position === "hidden" ? t("settings.general.overlayHiddenHint") : undefined
            }
            onChange={(e) =>
              update((x) => ({
                ...x,
                overlay: { ...x.overlay, position: e.target.value as OverlayPosition },
              }))
            }
            options={overlayPositionOptions(t)}
          />
        </Row>
        <details className="mt-8 rounded-md border border-border px-4 py-3">
          <summary className="cursor-pointer text-lg font-semibold text-text">
            {t("settings.general.pasting")}
          </summary>
          <p className="mt-1 text-sm text-text-muted">{t("settings.general.pastingNote")}</p>
          <Row
            title={t("settings.general.pasteMethod")}
            hint={t("settings.general.pasteMethodHint")}
          >
            <Select
              label={t("settings.general.pasteMethod")}
              hideLabel
              value={s.insertion.method}
              onChange={(e) =>
                update((x) => ({
                  ...x,
                  insertion: { ...x.insertion, method: e.target.value as InsertionMethod },
                }))
              }
              options={pasteMethodOptions(t)}
            />
          </Row>
          <div className="flex flex-col gap-4 border-b border-border py-4">
            <RangedNumberInput
              label={t("settings.general.pasteDelay")}
              hint={t("settings.general.pasteDelayHint")}
              value={s.insertion.pasteDelayMs}
              range={PASTE_DELAY_RANGE}
              disabled={save.isPending}
              onValid={(pasteDelayMs) =>
                update((x) => ({ ...x, insertion: { ...x.insertion, pasteDelayMs } }))
              }
            />
            <RangedNumberInput
              label={t("settings.general.restoreDelay")}
              hint={t("settings.general.restoreDelayHint")}
              value={s.insertion.pasteRestoreDelayMs}
              range={RESTORE_DELAY_RANGE}
              disabled={save.isPending}
              onValid={(pasteRestoreDelayMs) =>
                update((x) => ({ ...x, insertion: { ...x.insertion, pasteRestoreDelayMs } }))
              }
            />
          </div>
          <Row
            title={t("settings.general.restoreClipboard")}
            hint={t("settings.general.restoreClipboardHint")}
          >
            <Switch
              label={t("settings.general.restoreClipboard")}
              hideLabel
              checked={s.insertion.restoreClipboard}
              disabled={save.isPending}
              onCheckedChange={(restoreClipboard) =>
                update((x) => ({ ...x, insertion: { ...x.insertion, restoreClipboard } }))
              }
            />
          </Row>
        </details>
        <HookSettings
          hook={s.hook}
          disabled={save.isPending}
          onChange={(hook) => update((x) => ({ ...x, hook }), t("settings.general.hookSaved"))}
        />
        <UpdatesSection />
      </div>
    );
  }

  return (
    <>
      <SettingsTabs />
      <PageHeader
        title={t("settings.general.title")}
        description={t("settings.general.description")}
      />
      {body}
    </>
  );
}
