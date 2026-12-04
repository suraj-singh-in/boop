import { HISTORY_KEY, USAGE_STATS_KEY } from "@/app/queryKeys";
import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { save } from "@tauri-apps/plugin-dialog";
import { CircleAlert, Copy, Download, Trash2 } from "lucide-react";
import { useNavigate, useParams } from "react-router";
import { BackLink } from "@/components/BackLink";
import { AiPanel } from "@/features/ai/AiPanel";
import { Recording } from "@/features/history/Recording";
import { PageHeader } from "@/components/PageHeader";
import { toast } from "@/components/toast/toastStore";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { cx } from "@/components/ui/cx";
import { Dialog } from "@/components/ui/Dialog";
import { EmptyState } from "@/components/ui/EmptyState";
import { Select } from "@/components/ui/Select";
import { Skeleton } from "@/components/ui/Skeleton";
import { formatRelativeDate } from "@/lib/format/date";
import {
  deleteTranscript,
  exportTranscript,
  getTranscript,
  updateTranscriptText,
  type TranscriptExportFormat,
} from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import { displayText, shortDuration } from "./historyView";
import {
  durationFromSegments,
  EXPORT_FORMATS,
  exportFileName,
  segmentTime,
  versions,
  type VersionKey,
} from "./transcriptView";

/** S8 — read, edit, export or delete one transcript. */
export function TranscriptPage() {
  const { id = "" } = useParams();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const now = useMemo(() => new Date(), []);
  const doc = useQuery({ queryKey: ["transcript", id], queryFn: () => getTranscript(id) });

  const current = doc.data ? displayText(doc.data) : "";
  // The draft belongs to one transcript text; a reload after saving starts fresh.
  const draftKey = `${id}|${current}`;
  const [draftState, setDraftState] = useState<{ key: string; text: string } | null>(null);
  const draft = draftState?.key === draftKey ? draftState.text : null;
  const setDraft = (t: string | null) =>
    setDraftState(t === null ? null : { key: draftKey, text: t });
  const [view, setView] = useState<VersionKey>("current");
  const [format, setFormat] = useState<TranscriptExportFormat>("txt");
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [showSegments, setShowSegments] = useState(false);

  const text = draft ?? current;
  const dirty = draft !== null && draft !== current;

  const invalidate = () => {
    void queryClient.invalidateQueries({ queryKey: ["transcript", id] });
    void queryClient.invalidateQueries({ queryKey: HISTORY_KEY });
  };
  const saveText = useMutation({
    mutationFn: (edited: string | null) => updateTranscriptText(id, edited),
    onSuccess: () => {
      invalidate();
      toast.success("Saved.");
    },
  });
  const remove = useMutation({
    mutationFn: () => deleteTranscript(id),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: HISTORY_KEY });
      void queryClient.invalidateQueries({ queryKey: USAGE_STATS_KEY });
      toast.success("Deleted.");
      void navigate("/history");
    },
  });
  const doExport = useMutation({
    mutationFn: async () => {
      const path = await save({
        defaultPath: exportFileName(current, format),
        filters: [{ name: format.toUpperCase(), extensions: [format] }],
      });
      if (!path) return null;
      return exportTranscript(id, format, path);
    },
    onSuccess: (written) => {
      if (written) toast.success(`Exported to ${written}`);
    },
  });

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      toast.success("Copied.");
    } catch (e) {
      toast.error(`Couldn't copy: ${errorMessage(e)}`);
    }
  };

  const back = <BackLink to="/history" label="History" />;

  if (doc.isPending) {
    return (
      <>
        {back}
        <div aria-busy="true" className="flex flex-col gap-3">
          <Skeleton height={28} width={240} />
          <Skeleton height={200} />
        </div>
      </>
    );
  }
  if (doc.isError) {
    return (
      <>
        {back}
        <EmptyState
          icon={<CircleAlert />}
          title="Couldn't open this transcript"
          description={errorMessage(doc.error)}
          action={
            <Button variant="secondary" onClick={() => void doc.refetch()}>
              Try again
            </Button>
          }
        />
      </>
    );
  }

  const d = doc.data;
  const all = versions(d, current);
  const shown = all.find((v) => v.key === view) ?? all[0];
  const duration = durationFromSegments(d.segments);
  const segments = [...d.segments].sort((a, b) => a.sequence - b.sequence);

  return (
    <>
      {back}
      <PageHeader
        title="Transcript"
        description={formatRelativeDate(d.createdAt, now)}
        actions={
          <>
            <Button
              variant="secondary"
              icon={<Copy className="h-4 w-4" />}
              onClick={() => void copy()}
            >
              Copy
            </Button>
            <Button
              variant="ghost"
              icon={<Trash2 className="h-4 w-4" />}
              onClick={() => setConfirmDelete(true)}
            >
              Delete
            </Button>
          </>
        }
      />

      <div
        role="radiogroup"
        aria-label="Version"
        className="mb-2 inline-flex rounded-nav border border-border p-0.5"
      >
        {all.map((v) => (
          <button
            key={v.key}
            type="button"
            role="radio"
            aria-checked={shown?.key === v.key}
            onClick={() => setView(v.key)}
            className={cx(
              "rounded-nav px-3 py-1 text-sm focus-visible:outline-2 focus-visible:outline-primary",
              shown?.key === v.key ? "bg-selected font-medium text-text" : "text-text-secondary",
            )}
          >
            {v.label}
          </button>
        ))}
      </div>

      {shown?.key === "current" ? (
        <>
          <label htmlFor="transcript-text" className="sr-only">
            Transcript text
          </label>
          <textarea
            id="transcript-text"
            value={text}
            onChange={(e) => setDraft(e.target.value)}
            rows={8}
            className="w-full rounded-nav border border-border-strong bg-surface px-3 py-2 text-base text-text focus-visible:outline-2 focus-visible:outline-primary"
          />
          <div className="mt-2 flex flex-wrap items-center gap-2">
            <Button
              disabled={!dirty}
              loading={saveText.isPending}
              onClick={() => saveText.mutate(text)}
            >
              Save
            </Button>
            {dirty && (
              <Button variant="ghost" onClick={() => setDraft(null)}>
                Discard changes
              </Button>
            )}
            {!dirty && d.editedText?.trim() && (
              <Button
                variant="ghost"
                loading={saveText.isPending}
                onClick={() => saveText.mutate(null)}
              >
                Restore original
              </Button>
            )}
            {saveText.isError && (
              <p role="alert" className="text-sm text-danger">
                {errorMessage(saveText.error)}
              </p>
            )}
          </div>
        </>
      ) : (
        <p
          data-testid="version-text"
          className="whitespace-pre-wrap rounded-nav border border-border bg-surface-muted px-3 py-2 text-base text-text"
        >
          {shown?.text || "(empty)"}
        </p>
      )}

      <dl className="mt-6 grid grid-cols-[auto_1fr] gap-x-6 gap-y-1 text-sm">
        <dt className="text-text-muted">Provider</dt>
        <dd className="flex items-center gap-2">
          {d.providerId}
          {d.processingLocation === "cloud" ? (
            <Badge variant="cloud" provider="online" />
          ) : (
            <Badge variant="local" />
          )}
        </dd>
        <dt className="text-text-muted">Model</dt>
        <dd>{d.modelId ?? "—"}</dd>
        <dt className="text-text-muted">Language</dt>
        <dd>{d.language ?? "—"}</dd>
        <dt className="text-text-muted">Length</dt>
        <dd>{duration === undefined ? "—" : shortDuration(duration)}</dd>
        <dt className="text-text-muted">Created</dt>
        <dd>{new Date(d.createdAt).toLocaleString()}</dd>
      </dl>

      <div className="mt-6 flex flex-wrap items-end gap-2">
        <Select
          label="Export as"
          value={format}
          onChange={(e) => setFormat(e.target.value as TranscriptExportFormat)}
          options={EXPORT_FORMATS}
        />
        <Button
          variant="secondary"
          icon={<Download className="h-4 w-4" />}
          loading={doExport.isPending}
          onClick={() => doExport.mutate()}
        >
          Export…
        </Button>
        {doExport.isError && (
          <p role="alert" className="text-sm text-danger">
            {errorMessage(doExport.error)}
          </p>
        )}
      </div>

      <Recording sessionId={d.sessionId} />

      <AiPanel
        className="mt-6"
        sourceType="transcript"
        sourceId={d.id}
        text={current}
        onReplace={(out) => saveText.mutate(out)}
      />

      {segments.length > 0 && (
        <section className="mt-6">
          <button
            type="button"
            aria-expanded={showSegments}
            aria-controls="segments"
            onClick={() => setShowSegments((s) => !s)}
            className="text-sm font-medium text-text-secondary hover:text-text"
          >
            {showSegments ? "Hide" : "Show"} segments ({segments.length})
          </button>
          {showSegments && (
            <ol id="segments" className="mt-2 flex flex-col gap-1 text-sm">
              {segments.map((s) => (
                <li key={s.id} className="flex gap-3">
                  <span className="w-14 shrink-0 font-mono text-xs text-text-muted">
                    {segmentTime(s.startMs)}
                  </span>
                  <span className="text-text">{s.text}</span>
                </li>
              ))}
            </ol>
          )}
        </section>
      )}

      <Dialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title="Delete this dictation?"
        description="It is removed from this computer and can't be recovered."
        footer={
          <>
            <Button variant="ghost" onClick={() => setConfirmDelete(false)}>
              Cancel
            </Button>
            <Button variant="danger" loading={remove.isPending} onClick={() => remove.mutate()}>
              Delete
            </Button>
          </>
        }
      >
        {remove.isError && (
          <p role="alert" className="text-sm text-danger">
            {errorMessage(remove.error)}
          </p>
        )}
      </Dialog>
    </>
  );
}
