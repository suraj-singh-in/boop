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
import { StatTile } from "@/components/ui/StatTile";
import { formatRelativeDate } from "@/lib/format/date";
import { createNote, getUsageStats, listSpeechProviders, searchHistory } from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import { onEvent } from "@/lib/ipc/events";
import { greeting, homeTiles, startOfWeek } from "./homeStats";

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

  return (
    <>
      <PageHeader
        title={greeting(now)}
        description="Hold your hotkey in any app to dictate."
        actions={
          <Button
            icon={<Plus className="h-4 w-4" />}
            loading={newNote.isPending}
            onClick={() => newNote.mutate()}
          >
            New note
          </Button>
        }
      />
      {newNote.isError && (
        <p role="alert" className="-mt-3 mb-4 text-sm text-danger">
          {errorMessage(newNote.error)}
        </p>
      )}

      <section aria-label="This week" className="mb-8 grid gap-3 sm:grid-cols-3">
        <StatTile
          label="Words dictated this week"
          value={tiles?.words ?? "—"}
          icon={<Mic className="h-4 w-4" />}
          loading={stats.isPending}
        />
        <StatTile
          label="Notes"
          value={tiles?.notes ?? "—"}
          icon={<NotebookPen className="h-4 w-4" />}
          loading={stats.isPending}
        />
        <StatTile
          label="Time saved this week"
          value={tiles?.saved ?? "—"}
          sublabel="Estimate vs typing at 40 wpm"
          icon={<Clock className="h-4 w-4" />}
          loading={stats.isPending}
        />
      </section>
      {stats.isError && (
        <p role="alert" className="-mt-6 mb-6 text-sm text-danger">
          Couldn't load this week's totals. {errorMessage(stats.error)}
        </p>
      )}

      <section aria-labelledby="recent-title" className="mb-8">
        <div className="mb-2 flex items-center justify-between">
          <h2
            id="recent-title"
            className="text-sm font-medium uppercase tracking-wide text-text-muted"
          >
            Recent
          </h2>
          <Link to="/history" className="text-sm text-primary hover:underline">
            See all
          </Link>
        </div>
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
        ) : recent.data.length === 0 ? (
          <EmptyState
            icon={<FileText />}
            title="Nothing dictated yet"
            description="Hold your hotkey in any app, speak, and let go. Your dictations show up here."
          />
        ) : (
          <ul className="divide-y divide-border rounded-card border border-border">
            {recent.data.map((e) => (
              <li key={e.transcriptId}>
                <Link
                  to={`/history/${e.transcriptId}`}
                  className="flex items-center gap-3 px-4 py-3 hover:bg-surface-muted focus-visible:outline-2 focus-visible:outline-primary"
                >
                  <span className="w-28 shrink-0 text-xs text-text-muted">
                    {e.startedAt ? formatRelativeDate(e.startedAt, now) : ""}
                  </span>
                  <span className="min-w-0 flex-1 truncate text-sm text-text">
                    {e.snippet || "(empty)"}
                  </span>
                  {e.mode === "note" && <Badge variant="neutral">Note</Badge>}
                  {e.processingLocation === "cloud" && <Badge variant="cloud" provider="online" />}
                </Link>
              </li>
            ))}
          </ul>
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
