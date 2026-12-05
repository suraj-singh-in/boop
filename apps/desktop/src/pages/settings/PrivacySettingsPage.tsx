import { CircleAlert } from "lucide-react";
import { PageHeader } from "@/components/PageHeader";
import { toast } from "@/components/toast/toastStore";
import { Button } from "@/components/ui/Button";
import { EmptyState } from "@/components/ui/EmptyState";
import { Select } from "@/components/ui/Select";
import { Skeleton } from "@/components/ui/Skeleton";
import { Switch } from "@/components/ui/Switch";
import { DeleteAllHistory } from "@/features/history/DeleteAllHistory";
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/ipc/errors";
import type { HistoryRetention } from "@/lib/ipc/generated/HistoryRetention";
import { retentionOptions } from "./privacySettings";
import { SettingsTabs } from "./SettingsTabs";
import { useSettings } from "./useSettings";

/** S16 — Local-only (P0-20), history retention and delete all. */
export function PrivacySettingsPage() {
  const t = useT();
  const { query, save } = useSettings();

  let body;
  if (query.isPending) {
    body = <Skeleton height={240} />;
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
    const persist = (next: typeof s, done: string) =>
      save.mutate(next, {
        onSuccess: () => toast.success(done),
        onError: (e) => toast.error(errorMessage(e)),
      });
    body = (
      <div className="flex flex-col gap-6">
        <section aria-labelledby="local-only" className="rounded-card border border-border p-4">
          <div className="flex items-start justify-between gap-4">
            <div>
              <h2 id="local-only" className="font-medium text-text">
                {t("settings.privacy.localOnly")}
              </h2>
              <p className="mt-1 text-sm text-text-secondary">
                {t("settings.privacy.localOnlyBody")}
              </p>
            </div>
            <Switch
              label={t("settings.privacy.localOnly")}
              hideLabel
              checked={s.localOnly}
              disabled={save.isPending}
              onCheckedChange={(localOnly) =>
                persist(
                  { ...s, localOnly },
                  t(localOnly ? "settings.privacy.localOnlyOn" : "settings.privacy.localOnlyOff"),
                )
              }
            />
          </div>
          {s.localOnly && s.activeSpeechProviderId !== "whisper-local" && (
            <p role="status" className="mt-3 text-sm text-warning">
              {t("settings.privacy.localOnlyWarning")}
            </p>
          )}
        </section>

        <section aria-labelledby="retention" className="rounded-card border border-border p-4">
          <h2 id="retention" className="font-medium text-text">
            {t("settings.privacy.history")}
          </h2>
          <p className="mb-3 mt-1 text-sm text-text-secondary">
            {t("settings.privacy.historyBody")}
          </p>
          <Select
            label={t("settings.privacy.keepDictations")}
            value={s.retention.history}
            disabled={save.isPending}
            onChange={(e) =>
              persist(
                {
                  ...s,
                  retention: { ...s.retention, history: e.target.value as HistoryRetention },
                },
                t("settings.privacy.historySaved"),
              )
            }
            options={retentionOptions(t)}
          />
          <div className="mt-4">
            <Switch
              label={t("settings.privacy.keepAudio")}
              description={t("settings.privacy.keepAudioHint")}
              checked={s.retention.keepAudio}
              disabled={save.isPending}
              onCheckedChange={(keepAudio) =>
                persist(
                  { ...s, retention: { ...s.retention, keepAudio } },
                  t(keepAudio ? "settings.privacy.audioKept" : "settings.privacy.audioNotKept"),
                )
              }
            />
          </div>
          <div className="mt-4">
            <DeleteAllHistory />
          </div>
        </section>
      </div>
    );
  }

  return (
    <>
      <SettingsTabs />
      <PageHeader
        title={t("settings.privacy.title")}
        description={t("settings.privacy.description")}
      />
      {body}
    </>
  );
}
