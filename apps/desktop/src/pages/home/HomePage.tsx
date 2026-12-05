import {
  HISTORY_KEY,
  SETTINGS_QUERY_KEY,
  SPEECH_PROVIDERS_KEY,
  USAGE_STATS_KEY,
} from "@/app/queryKeys";
import { useEffect, useMemo } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, Clock, FileText, Mic, NotebookPen, Plus } from "lucide-react";
import { Link, useNavigate } from "react-router";
import { PageHeader } from "@/components/PageHeader";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { EmptyState } from "@/components/ui/EmptyState";
import { Skeleton } from "@/components/ui/Skeleton";
import { Card } from "@/components/ui/Card";
import { formatRelativeDate } from "@/lib/format/date";
import { useLanguage, useT } from "@/i18n";
import { hotkeyLabel } from "@/overlay/overlayLabel";
import {
  createNote,
  getSettings,
  getUsageStats,
  listSpeechProviders,
  searchHistory,
} from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import { onEvent } from "@/lib/ipc/events";
import { clockTime, greetingKey, groupByDay, homeTiles, startOfWeek } from "./homeStats";

const GROUP_KEYS = {
  Today: "home.today",
  Yesterday: "home.yesterday",
  Earlier: "home.earlier",
} as const;

/** S6 — greeting, weekly stats, recent dictations and the active speech provider. */
export function HomePage() {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const now = useMemo(() => new Date(), []);
  const since = useMemo(() => startOfWeek(now).toISOString(), [now]);

  const stats = useQuery({
    queryKey: [...USAGE_STATS_KEY, since],
    queryFn: () => getUsageStats(since),
  });
  const recent = useQuery({
    queryKey: [...HISTORY_KEY, "", 0, 5],
    queryFn: () => searchHistory("", { limit: 5, offset: 0 }),
  });
  const providers = useQuery({ queryKey: SPEECH_PROVIDERS_KEY, queryFn: listSpeechProviders });
  const settings = useQuery({ queryKey: SETTINGS_QUERY_KEY, queryFn: getSettings });
  const commandHotkey = settings.data?.hotkeys.command;
  const newNote = useMutation({
    mutationFn: () => createNote("", ""),
    onSuccess: (note) => void navigate(`/notes/${note.id}`),
  });

  // A finished dictation changes the totals and the recent list.
  useEffect(() => {
    const off = onEvent("transcript_completed", () => {
      void queryClient.invalidateQueries({ queryKey: USAGE_STATS_KEY });
      void queryClient.invalidateQueries({ queryKey: HISTORY_KEY });
    });
    return () => void off.then((f) => f()).catch(() => undefined);
  }, [queryClient]);

  const tiles = stats.data ? homeTiles(stats.data, lang) : null;
  const active = providers.data?.find((p) => p.isActive);

  const groups = recent.data ? groupByDay(recent.data, now) : [];

  return (
    <>
      <PageHeader
        title={t(greetingKey(now))}
        description={t("home.description")}
        actions={
          <section
            aria-label={t("home.thisWeek")}
            aria-busy={stats.isPending || undefined}
            className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-pill border border-border bg-surface-muted px-3 py-1 text-sm text-text-secondary"
          >
            <span className="flex items-center gap-1">
              <Mic aria-hidden="true" className="h-3.5 w-3.5 text-icon" />
              <span className="font-medium text-text">{tiles?.words ?? "—"}</span>{" "}
              {t("home.wordsThisWeek")}
            </span>
            <span aria-hidden="true">·</span>
            <span className="flex items-center gap-1">
              <NotebookPen aria-hidden="true" className="h-3.5 w-3.5 text-icon" />
              <span className="font-medium text-text">{tiles?.notes ?? "—"}</span>{" "}
              {t("home.notesCount")}
            </span>
            <span aria-hidden="true">·</span>
            <span className="flex items-center gap-1" title={t("home.savedTitle")}>
              <Clock aria-hidden="true" className="h-3.5 w-3.5 text-icon" />≈
              <span className="font-medium text-text">{tiles?.saved ?? "—"}</span> {t("home.saved")}
              <span className="sr-only">{t("home.savedSr")}</span>
            </span>
          </section>
        }
      />
      {stats.isError && (
        <p role="alert" className="-mt-3 mb-4 text-sm text-danger">
          {t("home.statsError")} {errorMessage(stats.error)}
        </p>
      )}

      <Card variant="highlight" className="mb-8">
        <div className="flex flex-col items-start gap-3">
          <h2 className="font-display text-3xl text-text">{t("home.captureTitle")}</h2>
          <p className="text-sm text-text-secondary">{t("home.captureBody")}</p>
          <Button
            variant="primary"
            size="sm"
            icon={<Plus className="h-4 w-4" />}
            loading={newNote.isPending}
            onClick={() => newNote.mutate()}
          >
            {t("home.newNote")}
          </Button>
          {newNote.isError && (
            <p role="alert" className="text-sm text-danger">
              {errorMessage(newNote.error)}
            </p>
          )}
        </div>
      </Card>

      {commandHotkey && (
        <p
          data-testid="command-tip"
          className="mb-8 rounded-card border border-border bg-surface-muted px-4 py-3 text-sm text-text-secondary"
        >
          {t("home.commandTip", { hotkey: hotkeyLabel(commandHotkey) })}
        </p>
      )}

      <section aria-label={t("home.recent")} className="mb-8">
        {recent.isPending ? (
          <div className="flex flex-col gap-2">
            {[0, 1, 2].map((i) => (
              <Skeleton key={i} height={48} />
            ))}
          </div>
        ) : recent.isError ? (
          <EmptyState
            icon={<CircleAlert />}
            title={t("home.loadErrorTitle")}
            description={errorMessage(recent.error)}
            action={
              <Button variant="secondary" onClick={() => void recent.refetch()}>
                {t("common.tryAgain")}
              </Button>
            }
          />
        ) : groups.length === 0 ? (
          <EmptyState
            icon={<FileText />}
            title={t("home.emptyTitle")}
            description={t("home.emptyBody")}
          />
        ) : (
          groups.map((g, gi) => (
            <div key={g.label} className="mb-4">
              <div className="mb-2 flex items-center justify-between">
                <h2 className="text-xs font-medium uppercase tracking-wide text-text-muted">
                  {t(GROUP_KEYS[g.label])}
                </h2>
                {gi === 0 && (
                  <Link to="/history" className="text-sm text-primary hover:underline">
                    {t("home.seeAll")}
                  </Link>
                )}
              </div>
              <ul className="divide-y divide-border rounded-card border border-border">
                {g.items.map((e) => (
                  <li key={e.transcriptId}>
                    <Link
                      to={`/history/${e.transcriptId}`}
                      className="flex items-center gap-3 px-4 py-3 hover:bg-surface-muted focus-visible:outline-2 focus-visible:outline-primary"
                    >
                      <span className="w-24 shrink-0 text-sm text-text-muted">
                        {e.startedAt
                          ? g.label === "Earlier"
                            ? formatRelativeDate(e.startedAt, now, lang)
                            : clockTime(e.startedAt)
                          : ""}
                      </span>
                      <span className="min-w-0 flex-1 truncate text-sm text-text">
                        {e.snippet || t("common.emptyText")}
                      </span>
                      {e.mode === "note" && <Badge variant="neutral">{t("common.note")}</Badge>}
                      {e.processingLocation === "cloud" && (
                        <Badge variant="cloud" provider={t("transcript.online")} />
                      )}
                    </Link>
                  </li>
                ))}
              </ul>
            </div>
          ))
        )}
      </section>

      <section
        aria-labelledby="provider-title"
        className="flex items-center justify-between gap-4 rounded-card border border-border p-4"
      >
        <div className="min-w-0">
          <h2 id="provider-title" className="text-sm text-text-muted">
            {t("home.providerTitle")}
          </h2>
          {providers.isPending ? (
            <Skeleton width={180} height={20} />
          ) : providers.isError ? (
            <p className="text-sm text-danger">{errorMessage(providers.error)}</p>
          ) : active ? (
            <p className="flex items-center gap-2 font-medium text-text">
              {active.displayName}
              {active.location === "cloud" ? (
                <Badge variant="cloud" provider={active.preset ?? t("transcript.online")} />
              ) : (
                <Badge variant="local" />
              )}
            </p>
          ) : (
            <p className="text-sm text-text-muted">{t("home.noProvider")}</p>
          )}
        </div>
        <Button variant="secondary" size="sm" onClick={() => void navigate("/settings/speech")}>
          {t("home.change")}
        </Button>
      </section>
    </>
  );
}
