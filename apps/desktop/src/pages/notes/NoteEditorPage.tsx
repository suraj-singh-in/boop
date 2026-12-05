import { HISTORY_KEY } from "@/app/queryKeys";
import { useCallback, useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CircleAlert, Mic, Pause, Play, Square, Download, Trash2 } from "lucide-react";
import { useNavigate, useParams } from "react-router";
import { BackLink } from "@/components/BackLink";
import { AiPanel } from "@/features/ai/AiPanel";
import { toast } from "@/components/toast/toastStore";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { EmptyState } from "@/components/ui/EmptyState";
import { Skeleton } from "@/components/ui/Skeleton";
import { useLanguage, useT } from "@/i18n";
import { formatDateTime } from "@/lib/format/date";
import { formatDuration } from "@/lib/format/duration";
import { save } from "@tauri-apps/plugin-dialog";
import {
  deleteNote,
  exportNote,
  getNote,
  getTranscript,
  updateNote,
  type Note,
} from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import { segmentTime } from "@/pages/history/transcriptView";
import {
  appendToNotes,
  AUTOSAVE_MS,
  MAX_TITLE_CHARS,
  noteAiText,
  saveLabel,
  type SaveStatus,
} from "./noteEditor";
import { useNoteRecording } from "./useNoteRecording";

/** S10 — note editor: title, typed notes with autosave, live transcript and record controls. */
export function NoteEditorPage() {
  const t = useT();
  const { id = "" } = useParams();
  const note = useQuery({ queryKey: ["note", id], queryFn: () => getNote(id) });
  const back = <BackLink to="/notes" label={t("nav.notes")} />;
  if (note.isPending) {
    return (
      <>
        {back}
        <div aria-busy="true" className="flex flex-col gap-3">
          <Skeleton height={36} width={320} />
          <Skeleton height={280} />
        </div>
      </>
    );
  }
  if (note.isError) {
    return (
      <>
        {back}
        <EmptyState
          icon={<CircleAlert />}
          title={t("noteEditor.openError")}
          description={errorMessage(note.error)}
          action={
            <Button variant="secondary" onClick={() => void note.refetch()}>
              {t("common.tryAgain")}
            </Button>
          }
        />
      </>
    );
  }
  return (
    <>
      {back}
      <NoteEditor key={note.data.id} note={note.data} />
    </>
  );
}

function NoteEditor({ note }: { note: Note }) {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [title, setTitle] = useState(note.title);
  const [body, setBody] = useState(note.bodyMarkdown);
  const [savedSnap, setSavedSnap] = useState({ title: note.title, body: note.bodyMarkdown });
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const saved = useRef(savedSnap);
  const latest = useRef({ title, body });
  useEffect(() => {
    latest.current = { title, body };
  }, [title, body]);
  // The note changed on disk (a recording just filled an untitled, empty note): show it,
  // unless the user has edits that aren't saved yet — those win and autosave as usual.
  useEffect(() => {
    const unsaved =
      latest.current.title !== saved.current.title || latest.current.body !== saved.current.body;
    if (unsaved) return;
    const next = { title: note.title, body: note.bodyMarkdown };
    saved.current = next;
    latest.current = next;
    setSavedSnap(next);
    setTitle(next.title);
    setBody(next.body);
  }, [note.title, note.bodyMarkdown]);
  const dirty = title !== savedSnap.title || body !== savedSnap.body;
  const status: SaveStatus = saving ? "saving" : failed ? "error" : dirty ? "pending" : "saved";

  const persist = useCallback(
    async (newTitle: string, newBody: string) => {
      setSaving(true);
      try {
        await updateNote(note.id, newTitle, newBody);
        saved.current = { title: newTitle, body: newBody };
        setSavedSnap({ title: newTitle, body: newBody });
        setFailed(false);
        void queryClient.invalidateQueries({ queryKey: ["notes"] });
      } catch {
        setFailed(true);
      } finally {
        setSaving(false);
      }
    },
    [note.id, queryClient],
  );

  // Autosave 1 s after the last change (title or body).
  useEffect(() => {
    if (!dirty || title.length > MAX_TITLE_CHARS) return;
    const timer = setTimeout(() => void persist(title, body), AUTOSAVE_MS);
    return () => clearTimeout(timer);
  }, [title, body, dirty, persist]);

  // Leaving the page saves what is still pending.
  useEffect(
    () => () => {
      const { title: lastTitle, body: lastBody } = latest.current;
      if (
        (lastTitle !== saved.current.title || lastBody !== saved.current.body) &&
        lastTitle.length <= MAX_TITLE_CHARS
      ) {
        void updateNote(note.id, lastTitle, lastBody).catch(() => undefined);
      }
    },
    [note.id],
  );

  const rec = useNoteRecording(note.id, () => {
    void queryClient.invalidateQueries({ queryKey: ["note", note.id] });
    void queryClient.invalidateQueries({ queryKey: HISTORY_KEY });
  });

  // The saved transcript of the last recording, when not recording now.
  const saved_transcript = useQuery({
    queryKey: ["transcript", note.transcriptId],
    queryFn: () => getTranscript(note.transcriptId ?? ""),
    enabled: Boolean(note.transcriptId) && rec.phase === "idle" && rec.segments.length === 0,
  });
  const segments =
    rec.phase !== "idle" || rec.segments.length > 0
      ? rec.segments
      : [...(saved_transcript.data?.segments ?? [])].sort((a, b) => a.sequence - b.sequence);

  const remove = useMutation({
    mutationFn: () => deleteNote(note.id),
    onSuccess: () => {
      saved.current = latest.current; // nothing left to save
      void queryClient.invalidateQueries({ queryKey: ["notes"] });
      toast.success(t("noteEditor.deleted"));
      void navigate("/notes");
    },
  });

  const doExport = useMutation({
    mutationFn: async () => {
      const path = await save({
        defaultPath: `${(title.trim() || t("noteEditor.defaultFileName")).replace(/[<>:"/\\|?*]/g, " ").trim()}.md`,
        filters: [
          { name: t("noteEditor.exportMarkdown"), extensions: ["md"] },
          { name: t("noteEditor.exportText"), extensions: ["txt"] },
        ],
      });
      if (!path) return null;
      const format = path.toLowerCase().endsWith(".txt") ? "txt" : "md";
      return exportNote(note.id, format, path);
    },
    onSuccess: (written) => {
      if (written) toast.success(t("noteEditor.exportedTo", { path: written }));
    },
    onError: (e) => toast.error(errorMessage(e)),
  });

  const copySegment = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      toast.success(t("noteEditor.copied"));
    } catch (e) {
      toast.error(t("noteEditor.copyFailed", { error: errorMessage(e) }));
    }
  };

  const titleError =
    title.length > MAX_TITLE_CHARS ? t("noteEditor.titleTooLong", { max: MAX_TITLE_CHARS }) : null;
  const recording = rec.phase === "recording" || rec.phase === "paused";

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-start gap-3">
        <div className="min-w-0 flex-1">
          <h1 className="sr-only">{title.trim() || t("noteEditor.untitled")}</h1>
          <label htmlFor="note-title" className="sr-only">
            {t("noteEditor.title")}
          </label>
          <input
            id="note-title"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder={t("noteEditor.untitled")}
            aria-invalid={titleError ? true : undefined}
            aria-describedby={titleError ? "note-title-error" : undefined}
            className="w-full rounded-nav border border-transparent bg-transparent px-1 py-1 text-xl font-semibold text-text hover:border-border focus-visible:border-border-strong focus-visible:outline-2 focus-visible:outline-primary"
          />
          <p className="px-1 text-xs text-text-muted" data-testid="note-created">
            {t("noteEditor.created", { date: formatDateTime(note.createdAt, lang) })}
          </p>
          {titleError && (
            <p id="note-title-error" role="alert" className="px-1 text-sm text-danger">
              {titleError}
            </p>
          )}
        </div>
        <div className="flex items-center gap-2">
          <span aria-live="polite" className="text-xs text-text-muted" data-testid="save-status">
            {saveLabel(status, lang)}
          </span>
          <Button
            variant="ghost"
            icon={<Download className="h-4 w-4" />}
            loading={doExport.isPending}
            disabled={recording}
            onClick={() => doExport.mutate()}
          >
            {t("noteEditor.export")}
          </Button>
          <Button
            variant="ghost"
            icon={<Trash2 className="h-4 w-4" />}
            onClick={() => setConfirmDelete(true)}
            disabled={recording}
          >
            {t("noteEditor.delete")}
          </Button>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2 rounded-card border border-border p-3">
        {rec.phase === "idle" && (
          <Button icon={<Mic className="h-4 w-4" />} onClick={rec.start}>
            {note.transcriptId ? t("noteEditor.recordAgain") : t("noteEditor.record")}
          </Button>
        )}
        {rec.phase === "starting" && <Button loading>{t("noteEditor.starting")}</Button>}
        {rec.phase === "recording" && (
          <Button variant="secondary" icon={<Pause className="h-4 w-4" />} onClick={rec.pause}>
            {t("noteEditor.pause")}
          </Button>
        )}
        {rec.phase === "paused" && (
          <Button variant="secondary" icon={<Play className="h-4 w-4" />} onClick={rec.resume}>
            {t("noteEditor.resume")}
          </Button>
        )}
        {recording && (
          <Button variant="secondary" icon={<Square className="h-4 w-4" />} onClick={rec.stop}>
            {t("noteEditor.stop")}
          </Button>
        )}
        {rec.phase === "finishing" && <Button loading>{t("noteEditor.finishing")}</Button>}
        {rec.phase !== "idle" && (
          <span
            className="font-mono text-sm text-text-secondary tabular-nums"
            data-testid="elapsed"
          >
            {rec.phase === "paused" ? t("noteEditor.pausedPrefix") : ""}
            {formatDuration(rec.elapsedMs)}
          </span>
        )}
        {rec.location === "cloud" ? (
          <Badge variant="cloud" provider={t("noteEditor.online")} />
        ) : rec.location === "local" ? (
          <Badge variant="local" />
        ) : null}
        {note.transcriptId && rec.phase === "idle" && (
          <span className="text-xs text-text-muted">{t("noteEditor.replaceNote")}</span>
        )}
        {rec.error && (
          <p role="alert" className="w-full text-sm text-danger">
            {rec.error}
          </p>
        )}
      </div>

      <div className="grid gap-4 md:grid-cols-2">
        <section aria-labelledby="live-title" className="flex min-h-64 flex-col">
          <h2 id="live-title" className="mb-2 text-sm font-medium text-text-muted">
            {t("noteEditor.transcript")}
          </h2>
          <ol
            aria-live="polite"
            className="flex-1 overflow-y-auto rounded-card border border-border bg-surface-muted p-3 text-sm"
          >
            {segments.length === 0 ? (
              <li className="text-text-muted">
                {recording ? t("noteEditor.listening") : t("noteEditor.pressRecord")}
              </li>
            ) : (
              segments.map((s) => (
                <li key={s.id} className="flex gap-3 py-0.5">
                  <button
                    type="button"
                    title={t("noteEditor.copyLine")}
                    aria-label={t("noteEditor.copyLineAt", { time: segmentTime(s.startMs) })}
                    onClick={() => void copySegment(s.text)}
                    className="w-14 shrink-0 text-left font-mono text-xs text-primary hover:underline"
                  >
                    {segmentTime(s.startMs)}
                  </button>
                  <span className="text-text">{s.text}</span>
                </li>
              ))
            )}
          </ol>
        </section>
        <section className="flex min-h-64 flex-col">
          <h2 id="notes-title" className="mb-2 text-sm font-medium text-text-muted">
            <label htmlFor="note-body">{t("noteEditor.yourNotes")}</label>
          </h2>
          <textarea
            id="note-body"
            value={body}
            onChange={(e) => setBody(e.target.value)}
            placeholder={t("noteEditor.bodyPlaceholder")}
            className="min-h-64 flex-1 resize-y rounded-card border border-border-strong bg-surface p-3 text-base text-text focus-visible:outline-2 focus-visible:outline-primary"
          />
        </section>
      </div>

      <AiPanel
        sourceType="note"
        sourceId={note.id}
        text={noteAiText(segments.map((x) => x.text).join(" "), body)}
        onInsert={(out) => setBody((b) => appendToNotes(b, out))}
      />

      <Dialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title={t("noteEditor.deleteTitle")}
        description={t("noteEditor.deleteBody")}
        footer={
          <>
            <Button variant="ghost" onClick={() => setConfirmDelete(false)}>
              {t("common.cancel")}
            </Button>
            <Button variant="danger" loading={remove.isPending} onClick={() => remove.mutate()}>
              {t("noteEditor.delete")}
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
    </div>
  );
}
