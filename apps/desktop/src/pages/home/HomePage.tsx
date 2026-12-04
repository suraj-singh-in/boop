import { HISTORY_KEY, SPEECH_PROVIDERS_KEY, USAGE_STATS_KEY } from "@/app/queryKeys";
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
import { createNote, getUsageStats, listSpeechProviders, searchHistory } from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import { onEvent } from "@/lib/ipc/events";
import { clockTime, greeting, groupByDay, homeTiles, startOfWeek } from "./homeStats";

/** S6 — greeting, weekly stats, recent dictations and the active speech provider. */
export function HomePage() {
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

  const tiles = stats.data ? homeTiles(stats.data) : null;
  const active = providers.data?.find((p) => p.isActive);

  const groups = recent.data ? groupByDay(recent.data, now) : [];

  return (
    <>
      <PageHeader
        title={greeting(now)}
        description="Hold your hotkey in any app to dictate."
        actions={
          <section
            aria-label="This week"
            aria-busy={stats.isPending || undefined}
            className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-pill border border-border bg-surface-muted px-3 py-1 text-sm text-text-secondary"
          >
            <span className="flex items-center gap-1">
              <Mic aria-hidden="true" className="h-3.5 w-3.5 text-icon" />
              <span className="font-medium text-text">{tiles?.words ?? "—"}</span> words this week
            </span>
            <span aria-hidden="true">·</span>
            <span className="flex items-center gap-1">
              <NotebookPen aria-hidden="true" className="h-3.5 w-3.5 text-icon" />
              <span className="font-medium text-text">{tiles?.notes ?? "—"}</span> notes
            </span>
            <span aria-hidden="true">·</span>
            <span className="flex items-center gap-1" title="Estimate vs typing at 40 wpm">
              <Clock aria-hidden="true" className="h-3.5 w-3.5 text-icon" />≈
              <span className="font-medium text-text">{tiles?.saved ?? "—"}</span> saved
              <span className="sr-only">(estimate vs typing at 40 wpm)</span>
            </span>
          </section>
        }
      />
      {stats.isError && (
        <p role="alert" className="-mt-3 mb-4 text-sm text-danger">
          Couldn't load this week's totals. {errorMessage(stats.error)}
        </p>
      )}

      <Card variant="highlight" className="mb-8">
        <div className="flex flex-col items-start gap-3">
          <h2 className="font-display text-3xl text-text">Capture a meeting or a long thought</h2>
          <p className="text-sm text-text-secondary">
            Start a note and talk. SayAI writes it down while you speak, on this computer.
          </p>
          <Button
            variant="strong"
            size="sm"
            icon={<Plus className="h-4 w-4" />}
            loading={newNote.isPending}
            onClick={() => newNote.mutate()}
          >
            New note
          </Button>
          {newNote.isError && (
            <p role="alert" className="text-sm text-danger">
              {errorMessage(newNote.error)}
            </p>
          )}
        </div>
      </Card>

      <section aria-label="Recent" className="mb-8">
        {recent.isPending ? (
          <div className="flex flex-col gap-2">
            {[0, 1, 2].map((i) => (
              <Skeleton key={i} height={48} />
            ))}
          </div>
        ) : recent.isError ? (
          <EmptyState
            icon={<CircleAlert />}
            title="Couldn't load history"
            description={errorMessage(recent.error)}
            action={
              <Button variant="secondary" onClick={() => void recent.refetch()}>
                Try again
              </Button>
            }
          />
        ) : groups.length === 0 ? (
          <EmptyState
            icon={<FileText />}
            title="Nothing dictated yet"
            description="Hold your hotkey in any app, speak, and let go. Your dictations show up here."
          />
        ) : (
          groups.map((g, gi) => (
            <div key={g.label} className="mb-4">
              <div className="mb-2 flex items-center justify-between">
                <h2 className="text-xs font-medium uppercase tracking-wide text-text-muted">
                  {g.label}
                </h2>
                {gi === 0 && (
                  <Link to="/history" className="text-sm text-primary hover:underline">
                    See all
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
                            ? formatRelativeDate(e.startedAt, now)
                            : clockTime(e.startedAt)
                          : ""}
                      </span>
                      <span className="min-w-0 flex-1 truncate text-sm text-text">
                        {e.snippet || "(empty)"}
                      </span>
                      {e.mode === "note" && <Badge variant="neutral">Note</Badge>}
                      {e.processingLocation === "cloud" && (
                        <Badge variant="cloud" provider="online" />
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
            Speech provider
          </h2>
          {providers.isPending ? (
            <Skeleton width={180} height={20} />
          ) : providers.isError ? (
            <p className="text-sm text-danger">{errorMessage(providers.error)}</p>
          ) : active ? (
            <p className="flex items-center gap-2 font-medium text-text">
              {active.displayName}
              {active.location === "cloud" ? (
                <Badge variant="cloud" provider={active.preset ?? "online"} />
              ) : (
                <Badge variant="local" />
              )}
            </p>
          ) : (
            <p className="text-sm text-text-muted">None selected</p>
          )}
        </div>
        <Button variant="secondary" size="sm" onClick={() => void navigate("/settings/speech")}>
          Change
        </Button>
      </section>
    </>
  );
}
