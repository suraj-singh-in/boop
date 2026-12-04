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
  const { id = "" } = useParams();
  const note = useQuery({ queryKey: ["note", id], queryFn: () => getNote(id) });
  const back = <BackLink to="/notes" label="Notes" />;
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
          title="Couldn't open this note"
          description={errorMessage(note.error)}
          action={
            <Button variant="secondary" onClick={() => void note.refetch()}>
              Try again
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
  const dirty = title !== savedSnap.title || body !== savedSnap.body;
  const status: SaveStatus = saving ? "saving" : failed ? "error" : dirty ? "pending" : "saved";

  const persist = useCallback(
    async (t: string, b: string) => {
      setSaving(true);
      try {
        await updateNote(note.id, t, b);
        saved.current = { title: t, body: b };
        setSavedSnap({ title: t, body: b });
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
    const t = setTimeout(() => void persist(title, body), AUTOSAVE_MS);
    return () => clearTimeout(t);
  }, [title, body, dirty, persist]);

  // Leaving the page saves what is still pending.
  useEffect(
    () => () => {
      const { title: t, body: b } = latest.current;
      if ((t !== saved.current.title || b !== saved.current.body) && t.length <= MAX_TITLE_CHARS) {
        void updateNote(note.id, t, b).catch(() => undefined);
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
      toast.success("Note deleted.");
      void navigate("/notes");
    },
  });

  const doExport = useMutation({
    mutationFn: async () => {
      const path = await save({
        defaultPath: `${(title.trim() || "note").replace(/[<>:"/\\|?*]/g, " ").trim()}.md`,
        filters: [
          { name: "Markdown", extensions: ["md"] },
          { name: "Text", extensions: ["txt"] },
        ],
      });
      if (!path) return null;
      const format = path.toLowerCase().endsWith(".txt") ? "txt" : "md";
      return exportNote(note.id, format, path);
    },
    onSuccess: (written) => {
      if (written) toast.success(`Exported to ${written}`);
    },
    onError: (e) => toast.error(errorMessage(e)),
  });

  const copySegment = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      toast.success("Copied.");
    } catch (e) {
      toast.error(`Couldn't copy: ${errorMessage(e)}`);
    }
  };

  const titleError =
    title.length > MAX_TITLE_CHARS ? `Keep the title under ${MAX_TITLE_CHARS} characters.` : null;
  const recording = rec.phase === "recording" || rec.phase === "paused";

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-start gap-3">
        <div className="min-w-0 flex-1">
          <h1 className="sr-only">{title.trim() || "Untitled note"}</h1>
          <label htmlFor="note-title" className="sr-only">
            Title
          </label>
          <input
            id="note-title"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Untitled note"
            aria-invalid={titleError ? true : undefined}
            aria-describedby={titleError ? "note-title-error" : undefined}
            className="w-full rounded-nav border border-transparent bg-transparent px-1 py-1 text-xl font-semibold text-text hover:border-border focus-visible:border-border-strong focus-visible:outline-2 focus-visible:outline-primary"
          />
          {titleError && (
            <p id="note-title-error" role="alert" className="px-1 text-sm text-danger">
              {titleError}
            </p>
          )}
        </div>
        <div className="flex items-center gap-2">
          <span aria-live="polite" className="text-xs text-text-muted" data-testid="save-status">
            {saveLabel(status)}
          </span>
          <Button
            variant="ghost"
            icon={<Download className="h-4 w-4" />}
            loading={doExport.isPending}
            disabled={recording}
            onClick={() => doExport.mutate()}
          >
            Export…
          </Button>
          <Button
            variant="ghost"
            icon={<Trash2 className="h-4 w-4" />}
            onClick={() => setConfirmDelete(true)}
            disabled={recording}
          >
            Delete
          </Button>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2 rounded-card border border-border p-3">
        {rec.phase === "idle" && (
          <Button icon={<Mic className="h-4 w-4" />} onClick={rec.start}>
            {note.transcriptId ? "Record again" : "Record"}
          </Button>
        )}
        {rec.phase === "starting" && <Button loading>Starting…</Button>}
        {rec.phase === "recording" && (
          <Button variant="secondary" icon={<Pause className="h-4 w-4" />} onClick={rec.pause}>
            Pause
          </Button>
        )}
        {rec.phase === "paused" && (
          <Button variant="secondary" icon={<Play className="h-4 w-4" />} onClick={rec.resume}>
            Resume
          </Button>
        )}
        {recording && (
          <Button variant="secondary" icon={<Square className="h-4 w-4" />} onClick={rec.stop}>
            Stop
          </Button>
        )}
        {rec.phase === "finishing" && <Button loading>Finishing…</Button>}
        {rec.phase !== "idle" && (
          <span
            className="font-mono text-sm text-text-secondary tabular-nums"
            data-testid="elapsed"
          >
            {rec.phase === "paused" ? "Paused · " : ""}
            {formatDuration(rec.elapsedMs)}
          </span>
        )}
        {rec.location === "cloud" ? (
          <Badge variant="cloud" provider="online" />
        ) : rec.location === "local" ? (
          <Badge variant="local" />
        ) : null}
        {note.transcriptId && rec.phase === "idle" && (
          <span className="text-xs text-text-muted">
            A new recording replaces the transcript shown here; the old one stays in History.
          </span>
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
            Transcript
          </h2>
          <ol
            aria-live="polite"
            className="flex-1 overflow-y-auto rounded-card border border-border bg-surface-muted p-3 text-sm"
          >
            {segments.length === 0 ? (
              <li className="text-text-muted">
                {recording
                  ? "Listening… text appears after each pause."
                  : "Press Record and start talking."}
              </li>
            ) : (
              segments.map((s) => (
                <li key={s.id} className="flex gap-3 py-0.5">
                  <button
                    type="button"
                    title="Copy this line"
                    aria-label={`Copy line at ${segmentTime(s.startMs)}`}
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
            <label htmlFor="note-body">Your notes</label>
          </h2>
          <textarea
            id="note-body"
            value={body}
            onChange={(e) => setBody(e.target.value)}
            placeholder="Type notes here (Markdown works)."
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
        title="Delete this note?"
        description="Your typed notes are removed. Its recording stays in History."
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
    </div>
  );
}
