import { useMemo, useState } from "react";
import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, Copy, ExternalLink, FileText, Search, Trash2 } from "lucide-react";
import { useNavigate } from "react-router";
import { HISTORY_KEY, SETTINGS_QUERY_KEY, USAGE_STATS_KEY } from "@/app/queryKeys";
import { PageHeader } from "@/components/PageHeader";
import { DeleteAllHistory } from "@/features/history/DeleteAllHistory";
import { toast } from "@/components/toast/toastStore";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { EmptyState } from "@/components/ui/EmptyState";
import { IconButton } from "@/components/ui/IconButton";
import { Input } from "@/components/ui/Input";
import { keyDisplayName } from "@/components/ui/hotkeyFormat";
import { Select } from "@/components/ui/Select";
import { Skeleton } from "@/components/ui/Skeleton";
import { Table, type TableColumn } from "@/components/ui/Table";
import { formatRelativeDate } from "@/lib/format/date";
import {
  deleteTranscript,
  getSettings,
  getTranscript,
  searchHistory,
  type HistoryEntry,
} from "@/lib/ipc/commands";
import { useLanguage, useT } from "@/i18n";
import { errorMessage } from "@/lib/ipc/errors";
import { useDebouncedValue } from "@/lib/useDebouncedValue";
import {
  displayText,
  filterEntries,
  hasFilters,
  highlightParts,
  NO_FILTERS,
  SEARCH_DEBOUNCE_MS,
  shortDuration,
  type DateFilter,
  type HistoryFilters,
  type ModeFilter,
  type WhereFilter,
  rowSnippet,
} from "./historyView";

const PAGE = 200;

function Snippet({ text }: { text: string }) {
  return (
    <span className="line-clamp-1">
      {highlightParts(text).map((p, i) =>
        p.match ? (
          <mark key={i} className="rounded-sm bg-selected px-0.5 text-text">
            {p.text}
          </mark>
        ) : (
          <span key={i}>{p.text}</span>
        ),
      )}
    </span>
  );
}

/** S7 — search, filter and manage dictation and note history. */
export function HistoryPage() {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const now = useMemo(() => new Date(), []);
  const [query, setQuery] = useState("");
  const debounced = useDebouncedValue(query.trim(), SEARCH_DEBOUNCE_MS);
  const [filters, setFilters] = useState<HistoryFilters>(NO_FILTERS);
  const [toDelete, setToDelete] = useState<HistoryEntry | null>(null);

  const settings = useQuery({ queryKey: SETTINGS_QUERY_KEY, queryFn: getSettings });
  const history = useInfiniteQuery({
    queryKey: [...HISTORY_KEY, "search", debounced],
    queryFn: ({ pageParam }) => searchHistory(debounced, { limit: PAGE, offset: pageParam }),
    initialPageParam: 0,
    getNextPageParam: (last, all) => (last.length < PAGE ? undefined : all.length * PAGE),
  });

  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: HISTORY_KEY });
    void queryClient.invalidateQueries({ queryKey: USAGE_STATS_KEY });
  };
  const remove = useMutation({
    mutationFn: (id: string) => deleteTranscript(id),
    onSuccess: () => {
      setToDelete(null);
      refresh();
      toast.success(t("history.deleted"));
    },
  });

  const copy = async (e: HistoryEntry) => {
    try {
      const doc = await getTranscript(e.transcriptId);
      await navigator.clipboard.writeText(displayText(doc));
      toast.success(t("history.copied"));
    } catch (err) {
      toast.error(t("history.copyFailed", { error: errorMessage(err) }));
    }
  };

  const loaded = useMemo(() => history.data?.pages.flat() ?? [], [history.data]);
  const rows = useMemo(() => filterEntries(loaded, filters, now), [loaded, filters, now]);
  const hotkey = settings.data
    ? settings.data.hotkeys.dictate.split("+").map(keyDisplayName).join(" + ")
    : t("history.yourHotkey");

  const columns: TableColumn<HistoryEntry>[] = [
    {
      id: "text",
      header: t("history.colText"),
      cell: (e) => <Snippet text={e.snippet || t("common.emptyText")} />,
      className: "max-w-0 w-full",
    },
    {
      id: "when",
      header: t("history.colWhen"),
      cell: (e) => (
        <span className="whitespace-nowrap text-text-secondary">
          {e.startedAt ? formatRelativeDate(e.startedAt, now, lang) : ""}
        </span>
      ),
      sortValue: (e) => e.startedAt ?? "",
    },
    {
      id: "duration",
      header: t("history.colLength"),
      align: "right",
      cell: (e) => <span className="text-text-secondary">{shortDuration(e.durationMs)}</span>,
      sortValue: (e) => e.durationMs ?? 0,
    },
    {
      id: "badges",
      header: t("history.colType"),
      cell: (e) => (
        <span className="flex gap-1">
          {e.mode === "note" && <Badge variant="neutral">{t("common.note")}</Badge>}
          {e.processingLocation === "cloud" ? (
            <Badge variant="cloud" provider={t("transcript.online")} />
          ) : e.processingLocation === "local" ? (
            <Badge variant="local" />
          ) : null}
        </span>
      ),
    },
    {
      id: "actions",
      header: t("history.colActions"),
      cell: (e) => {
        // Screen readers need to know which row a button acts on.
        const when = e.startedAt
          ? formatRelativeDate(e.startedAt, now, lang)
          : t("history.unknownTime");
        const which = t("history.rowDescription", {
          when,
          snippet: rowSnippet(e.snippet),
        });
        return (
          // Row click opens; the buttons must not also trigger it.
          <span className="flex gap-1" onClick={(ev) => ev.stopPropagation()}>
            <IconButton
              size="sm"
              label={t("history.copy", { what: which })}
              icon={<Copy className="h-4 w-4" />}
              onClick={() => void copy(e)}
            />
            <IconButton
              size="sm"
              label={t("history.open", { what: which })}
              icon={<ExternalLink className="h-4 w-4" />}
              onClick={() => void navigate(`/history/${e.transcriptId}`)}
            />
            <IconButton
              size="sm"
              label={t("history.delete", { what: which })}
              icon={<Trash2 className="h-4 w-4" />}
              onClick={() => setToDelete(e)}
            />
          </span>
        );
      },
    },
  ];

  const setFilter = <K extends keyof HistoryFilters>(k: K, v: HistoryFilters[K]) =>
    setFilters((f) => ({ ...f, [k]: v }));

  let body;
  if (history.isPending) {
    body = (
      <div aria-busy="true" className="flex flex-col gap-2">
        {[0, 1, 2, 3].map((i) => (
          <Skeleton key={i} height={40} />
        ))}
      </div>
    );
  } else if (history.isError) {
    body = (
      <EmptyState
        icon={<CircleAlert />}
        title={t("history.loadError")}
        description={errorMessage(history.error)}
        action={
          <Button variant="secondary" onClick={() => void history.refetch()}>
            {t("common.tryAgain")}
          </Button>
        }
      />
    );
  } else if (loaded.length === 0 && debounced === "") {
    body = (
      <EmptyState
        icon={<FileText />}
        title={t("history.emptyTitle")}
        description={t("history.emptyBody", { hotkey })}
      />
    );
  } else if (rows.length === 0) {
    body = (
      <EmptyState
        icon={<Search />}
        title={t("history.noMatches")}
        description={
          debounced
            ? t("history.noMatchesSearch", { query: debounced })
            : t("history.noMatchesFilters")
        }
        action={
          hasFilters(filters) ? (
            <Button variant="secondary" onClick={() => setFilters(NO_FILTERS)}>
              {t("history.clearFilters")}
            </Button>
          ) : undefined
        }
      />
    );
  } else {
    body = (
      <>
        <Table
          caption={t("history.tableCaption")}
          columns={columns}
          rows={rows}
          rowKey={(e) => e.transcriptId}
          onRowClick={(e) => void navigate(`/history/${e.transcriptId}`)}
        />
        {history.hasNextPage && (
          <div className="mt-3 flex justify-center">
            <Button
              variant="secondary"
              loading={history.isFetchingNextPage}
              onClick={() => void history.fetchNextPage()}
            >
              {t("common.loadMore")}
            </Button>
          </div>
        )}
      </>
    );
  }

  return (
    <>
      <PageHeader title={t("history.title")} description={t("history.description")} />
      <div className="mb-4 flex flex-wrap items-end gap-3">
        <Input
          label={t("history.search")}
          type="search"
          placeholder={t("history.searchPlaceholder")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          wrapperClassName="min-w-56 flex-1"
        />
        <Select
          label={t("history.type")}
          value={filters.mode}
          onChange={(e) => setFilter("mode", e.target.value as ModeFilter)}
          options={[
            { value: "all", label: t("common.all") },
            { value: "dictation", label: t("history.dictation") },
            { value: "note", label: t("history.notes") },
          ]}
        />
        <Select
          label={t("history.where")}
          value={filters.where}
          onChange={(e) => setFilter("where", e.target.value as WhereFilter)}
          options={[
            { value: "all", label: t("common.all") },
            { value: "local", label: t("history.thisComputer") },
            { value: "cloud", label: t("history.online") },
          ]}
        />
        <Select
          label={t("history.date")}
          value={filters.date}
          onChange={(e) => setFilter("date", e.target.value as DateFilter)}
          options={[
            { value: "any", label: t("history.anyTime") },
            { value: "today", label: t("history.today") },
            { value: "7d", label: t("history.last7") },
            { value: "30d", label: t("history.last30") },
          ]}
        />
      </div>

      {body}

      {loaded.length > 0 && (
        <div className="mt-8 border-t border-border pt-4">
          <DeleteAllHistory />
        </div>
      )}

      <Dialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title={t("history.deleteTitle")}
        description={t("history.deleteBody")}
        footer={
          <>
            <Button variant="ghost" onClick={() => setToDelete(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="danger"
              loading={remove.isPending}
              onClick={() => toDelete && remove.mutate(toDelete.transcriptId)}
            >
              {t("common.delete")}
            </Button>
          </>
        }
      >
        {toDelete && <p className="text-sm text-text-secondary">{toDelete.snippet}</p>}
        {remove.isError && (
          <p role="alert" className="mt-2 text-sm text-danger">
            {errorMessage(remove.error)}
          </p>
        )}
      </Dialog>
    </>
  );
}
