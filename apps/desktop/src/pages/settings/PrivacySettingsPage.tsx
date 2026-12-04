import { CircleAlert } from "lucide-react";
import { PageHeader } from "@/components/PageHeader";
import { toast } from "@/components/toast/toastStore";
import { Button } from "@/components/ui/Button";
import { EmptyState } from "@/components/ui/EmptyState";
import { Select } from "@/components/ui/Select";
import { Skeleton } from "@/components/ui/Skeleton";
import { Switch } from "@/components/ui/Switch";
import { DeleteAllHistory } from "@/features/history/DeleteAllHistory";
import { errorMessage } from "@/lib/ipc/errors";
import type { HistoryRetention } from "@/lib/ipc/generated/HistoryRetention";
import { RETENTION_OPTIONS } from "./privacySettings";
import { SettingsTabs } from "./SettingsTabs";
import { useSettings } from "./useSettings";

/** S16 — Local-only (P0-20), history retention and delete all. */
export function PrivacySettingsPage() {
  const { query, save } = useSettings();

  let body;
  if (query.isPending) {
    body = <Skeleton height={240} />;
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
                Local-only
              </h2>
              <p className="mt-1 text-sm text-text-secondary">
                Nothing you say or write leaves this computer. Online speech and AI providers are
                blocked. Downloads you start yourself (models) and AI running on this computer
                (Ollama) still work.
              </p>
            </div>
            <Switch
              label="Local-only"
              hideLabel
              checked={s.localOnly}
              disabled={save.isPending}
              onCheckedChange={(localOnly) =>
                persist({ ...s, localOnly }, localOnly ? "Local-only is on." : "Local-only is off.")
              }
            />
          </div>
          {s.localOnly && s.activeSpeechProviderId !== "whisper-local" && (
            <p role="status" className="mt-3 text-sm text-warning">
              Your default speech provider is online, so dictation won't work until you pick Whisper
              on this computer in Speech.
            </p>
          )}
        </section>

        <section aria-labelledby="retention" className="rounded-card border border-border p-4">
          <h2 id="retention" className="font-medium text-text">
            History
          </h2>
          <p className="mb-3 mt-1 text-sm text-text-secondary">
            How long dictations stay in History. Notes are always kept until you delete them.
          </p>
          <Select
            label="Keep dictations"
            value={s.retention.history}
            disabled={save.isPending}
            onChange={(e) =>
              persist(
                {
                  ...s,
                  retention: { ...s.retention, history: e.target.value as HistoryRetention },
                },
                "History setting saved.",
              )
            }
            options={RETENTION_OPTIONS}
          />
          <div className="mt-4">
            <Switch
              label="Keep audio recordings"
              description="Save the recording with each dictation and note so you can play it back. Stored only on this computer and deleted with its history item."
              checked={s.retention.keepAudio}
              disabled={save.isPending}
              onCheckedChange={(keepAudio) =>
                persist(
                  { ...s, retention: { ...s.retention, keepAudio } },
                  keepAudio ? "Recordings will be kept." : "New recordings won't be kept.",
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
      <PageHeader title="Privacy" description="Local-only mode and history retention." />
      {body}
    </>
  );
}
