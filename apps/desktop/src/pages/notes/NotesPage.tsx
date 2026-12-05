import { useMemo, useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { CircleAlert, NotebookPen, Plus, Search } from "lucide-react";
import { Link, useNavigate } from "react-router";
import { PageHeader } from "@/components/PageHeader";
import { ImportAudioButton } from "@/features/import/ImportAudioButton";
import { Button } from "@/components/ui/Button";
import { EmptyState } from "@/components/ui/EmptyState";
import { Input } from "@/components/ui/Input";
import { Skeleton } from "@/components/ui/Skeleton";
import { formatRelativeDate } from "@/lib/format/date";
import { useLanguage, useT } from "@/i18n";
import { createNote, listNotes } from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import { useDebouncedValue } from "@/lib/useDebouncedValue";
import { SEARCH_DEBOUNCE_MS } from "@/pages/history/historyView";

/** S9 — notes, newest first, with search. */
export function NotesPage() {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNavigate();
  const now = useMemo(() => new Date(), []);
  const [query, setQuery] = useState("");
  const q = useDebouncedValue(query.trim(), SEARCH_DEBOUNCE_MS);
  const notes = useQuery({
    queryKey: ["notes", q],
    queryFn: () => listNotes(q || undefined, { limit: 100 }),
  });
  const create = useMutation({
    mutationFn: () => createNote("", ""),
    onSuccess: (n) => void navigate(`/notes/${n.id}`),
  });

  let body;
  if (notes.isPending) {
    body = (
      <div aria-busy="true" className="flex flex-col gap-2">
        {[0, 1, 2].map((i) => (
          <Skeleton key={i} height={56} />
        ))}
      </div>
    );
  } else if (notes.isError) {
    body = (
      <EmptyState
        icon={<CircleAlert />}
        title={t("notes.loadError")}
        description={errorMessage(notes.error)}
        action={
          <Button variant="secondary" onClick={() => void notes.refetch()}>
            {t("common.tryAgain")}
          </Button>
        }
      />
    );
  } else if (notes.data.length === 0) {
    body = q ? (
      <EmptyState
        icon={<Search />}
        title={t("notes.noMatches")}
        description={t("notes.noMatchesBody", { query: q })}
      />
    ) : (
      <EmptyState
        icon={<NotebookPen />}
        title={t("notes.emptyTitle")}
        description={t("notes.emptyBody")}
        action={<Button onClick={() => create.mutate()}>{t("notes.newNote")}</Button>}
      />
    );
  } else {
    body = (
      <ul className="divide-y divide-border rounded-card border border-border">
        {notes.data.map((n) => (
          <li key={n.id}>
            <Link
              to={`/notes/${n.id}`}
              className="flex flex-col gap-0.5 px-4 py-3 hover:bg-surface-muted focus-visible:outline-2 focus-visible:outline-primary"
            >
              <span className="flex items-baseline justify-between gap-3">
                <span className="truncate font-medium text-text">{n.title}</span>
                <span className="shrink-0 text-xs text-text-muted">
                  {formatRelativeDate(n.updatedAt, now, lang, true)}
                </span>
              </span>
              <span className="line-clamp-1 text-sm text-text-secondary">
                {n.preview || t("notes.emptyPreview")}
              </span>
            </Link>
          </li>
        ))}
      </ul>
    );
  }

  return (
    <>
      <PageHeader
        title={t("notes.title")}
        description={t("notes.description")}
        actions={
          <div className="flex items-center gap-2">
            <ImportAudioButton />
            <Button
              icon={<Plus className="h-4 w-4" />}
              loading={create.isPending}
              onClick={() => create.mutate()}
            >
              {t("notes.newNote")}
            </Button>
          </div>
        }
      />
      {create.isError && (
        <p role="alert" className="-mt-3 mb-4 text-sm text-danger">
          {errorMessage(create.error)}
        </p>
      )}
      <Input
        label={t("notes.searchLabel")}
        placeholder={t("notes.searchPlaceholder")}
        type="search"
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        wrapperClassName="mb-4"
      />
      {body}
    </>
  );
}
