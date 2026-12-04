import { useMemo, useState } from "react";
import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, Copy, ExternalLink, FileText, Search, Trash2 } from "lucide-react";
import { useNavigate } from "react-router";
import { SETTINGS_QUERY_KEY } from "@/app/queryKeys";
import { PageHeader } from "@/components/PageHeader";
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
  deleteAllHistory,
  deleteTranscript,
  getSettings,
  getTranscript,
  searchHistory,
  type HistoryEntry,
} from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import { useDebouncedValue } from "@/lib/useDebouncedValue";
import {
  DELETE_ALL_WORD,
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
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const now = useMemo(() => new Date(), []);
  const [query, setQuery] = useState("");
  const debounced = useDebouncedValue(query.trim(), SEARCH_DEBOUNCE_MS);
  const [filters, setFilters] = useState<HistoryFilters>(NO_FILTERS);
  const [toDelete, setToDelete] = useState<HistoryEntry | null>(null);
  const [deleteAllOpen, setDeleteAllOpen] = useState(false);
  const [confirmWord, setConfirmWord] = useState("");

  const settings = useQuery({ queryKey: SETTINGS_QUERY_KEY, queryFn: getSettings });
  const history = useInfiniteQuery({
    queryKey: ["history", "search", debounced],
    queryFn: ({ pageParam }) => searchHistory(debounced, { limit: PAGE, offset: pageParam }),
    initialPageParam: 0,
    getNextPageParam: (last, all) => (last.length < PAGE ? undefined : all.length * PAGE),
  });

  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: ["history"] });
    void queryClient.invalidateQueries({ queryKey: ["usage-stats"] });
  };
  const remove = useMutation({
    mutationFn: (id: string) => deleteTranscript(id),
    onSuccess: () => {
      setToDelete(null);
      refresh();
      toast.success("Deleted.");
    },
  });
  const removeAll = useMutation({
    mutationFn: () => deleteAllHistory(),
    onSuccess: (n) => {
      setDeleteAllOpen(false);
      setConfirmWord("");
      refresh();
      toast.success(n === 1 ? "Deleted 1 item." : `Deleted ${n} items.`);
    },
  });

  const copy = async (e: HistoryEntry) => {
    try {
      const doc = await getTranscript(e.transcriptId);
      await navigator.clipboard.writeText(displayText(doc));
      toast.success("Copied.");
    } catch (err) {
      toast.error(`Couldn't copy: ${errorMessage(err)}`);
    }
  };

  const loaded = useMemo(() => history.data?.pages.flat() ?? [], [history.data]);
  const rows = useMemo(() => filterEntries(loaded, filters, now), [loaded, filters, now]);
  const hotkey = settings.data
    ? settings.data.hotkeys.dictate.split("+").map(keyDisplayName).join(" + ")
    : "your hotkey";

  const columns: TableColumn<HistoryEntry>[] = [
    {
      id: "text",
      header: "Text",
      cell: (e) => <Snippet text={e.snippet || "(empty)"} />,
      className: "max-w-0 w-full",
    },
    {
      id: "when",
      header: "When",
      cell: (e) => (
        <span className="whitespace-nowrap text-text-secondary">
          {e.startedAt ? formatRelativeDate(e.startedAt, now) : ""}
        </span>
      ),
      sortValue: (e) => e.startedAt ?? "",
    },
    {
      id: "duration",
      header: "Length",
      align: "right",
      cell: (e) => <span className="text-text-secondary">{shortDuration(e.durationMs)}</span>,
      sortValue: (e) => e.durationMs ?? 0,
    },
    {
      id: "badges",
      header: "Type",
      cell: (e) => (
        <span className="flex gap-1">
          {e.mode === "note" && <Badge variant="neutral">Note</Badge>}
          {e.processingLocation === "cloud" ? (
            <Badge variant="cloud" provider="online" />
          ) : e.processingLocation === "local" ? (
            <Badge variant="local" />
          ) : null}
        </span>
      ),
    },
    {
      id: "actions",
      header: "Actions",
      cell: (e) => (
        // Row click opens; the buttons must not also trigger it.
        <span className="flex gap-1" onClick={(ev) => ev.stopPropagation()}>
          <IconButton
            size="sm"
            label="Copy"
            icon={<Copy className="h-4 w-4" />}
            onClick={() => void copy(e)}
          />
          <IconButton
            size="sm"
            label="Open"
            icon={<ExternalLink className="h-4 w-4" />}
            onClick={() => void navigate(`/history/${e.transcriptId}`)}
          />
          <IconButton
            size="sm"
            label="Delete"
            icon={<Trash2 className="h-4 w-4" />}
            onClick={() => setToDelete(e)}
          />
        </span>
      ),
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
        title="Couldn't load history"
        description={errorMessage(history.error)}
        action={
          <Button variant="secondary" onClick={() => void history.refetch()}>
            Try again
          </Button>
        }
      />
    );
  } else if (loaded.length === 0 && debounced === "") {
    body = (
      <EmptyState
        icon={<FileText />}
        title="Nothing here yet"
        description={`Hold ${hotkey} anywhere to dictate.`}
      />
    );
  } else if (rows.length === 0) {
    body = (
      <EmptyState
        icon={<Search />}
        title="No matches"
        description={
          debounced ? `Nothing found for "${debounced}".` : "Nothing matches these filters."
        }
        action={
          hasFilters(filters) ? (
            <Button variant="secondary" onClick={() => setFilters(NO_FILTERS)}>
              Clear filters
            </Button>
          ) : undefined
        }
      />
    );
  } else {
    body = (
      <>
        <Table
          caption="History"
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
              Load more
            </Button>
          </div>
        )}
      </>
    );
  }

  return (
    <>
      <PageHeader title="History" description="Everything you dictated, searchable." />
      <div className="mb-4 flex flex-wrap items-end gap-3">
        <Input
          label="Search"
          type="search"
          placeholder="Search your words"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          wrapperClassName="min-w-56 flex-1"
        />
        <Select
          label="Type"
          value={filters.mode}
          onChange={(e) => setFilter("mode", e.target.value as ModeFilter)}
          options={[
            { value: "all", label: "All" },
            { value: "dictation", label: "Dictation" },
            { value: "note", label: "Notes" },
          ]}
        />
        <Select
          label="Where"
          value={filters.where}
          onChange={(e) => setFilter("where", e.target.value as WhereFilter)}
          options={[
            { value: "all", label: "All" },
            { value: "local", label: "This computer" },
            { value: "cloud", label: "Online" },
          ]}
        />
        <Select
          label="Date"
          value={filters.date}
          onChange={(e) => setFilter("date", e.target.value as DateFilter)}
          options={[
            { value: "any", label: "Any time" },
            { value: "today", label: "Today" },
            { value: "7d", label: "Last 7 days" },
            { value: "30d", label: "Last 30 days" },
          ]}
        />
      </div>

      {body}

      {loaded.length > 0 && (
        <div className="mt-8 border-t border-border pt-4">
          <Button variant="ghost" onClick={() => setDeleteAllOpen(true)}>
            Delete all history…
          </Button>
        </div>
      )}

      <Dialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title="Delete this dictation?"
        description="It is removed from this computer and can't be recovered."
        footer={
          <>
            <Button variant="ghost" onClick={() => setToDelete(null)}>
              Cancel
            </Button>
            <Button
              variant="danger"
              loading={remove.isPending}
              onClick={() => toDelete && remove.mutate(toDelete.transcriptId)}
            >
              Delete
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

      <Dialog
        open={deleteAllOpen}
        onOpenChange={(open) => {
          setDeleteAllOpen(open);
          if (!open) setConfirmWord("");
        }}
        title="Delete all history?"
        description="Every dictation and note recording is removed from this computer. Your typed notes are kept. This can't be undone."
        footer={
          <>
            <Button variant="ghost" onClick={() => setDeleteAllOpen(false)}>
              Cancel
            </Button>
            <Button
              variant="danger"
              disabled={confirmWord !== DELETE_ALL_WORD}
              loading={removeAll.isPending}
              onClick={() => removeAll.mutate()}
            >
              Delete all
            </Button>
          </>
        }
      >
        <Input
          label={`Type ${DELETE_ALL_WORD} to confirm`}
          value={confirmWord}
          onChange={(e) => setConfirmWord(e.target.value)}
          autoComplete="off"
        />
        {removeAll.isError && (
          <p role="alert" className="mt-2 text-sm text-danger">
            {errorMessage(removeAll.error)}
          </p>
        )}
      </Dialog>
    </>
  );
}
