import { useEffect, useState } from "react";
import { useNavigate } from "react-router";
import { useQueryClient } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { FileAudio } from "lucide-react";
import { toast } from "@/components/toast/toastStore";
import { Button } from "@/components/ui/Button";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { useT } from "@/i18n";
import { cancelImport, importAudio } from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import { onEvent } from "@/lib/ipc/events";

const AUDIO_EXTENSIONS = ["wav", "mp3", "m4a", "aac", "mp4", "ogg", "oga", "flac"];

/** "Import audio…" (T-106): pick a file, transcribe it into a new note, open the note. */
export function ImportAudioButton() {
  const t = useT();
  const navigate = useNavigate();
  const qc = useQueryClient();
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);

  useEffect(() => {
    if (!busy) return;
    const off = onEvent("import_progress", setProgress);
    return () => void off.then((f) => f());
  }, [busy]);

  const start = async () => {
    const picked = await open({
      multiple: false,
      directory: false,
      filters: [{ name: t("importAudio.filterName"), extensions: AUDIO_EXTENSIONS }],
    });
    if (typeof picked !== "string") return;
    setBusy(true);
    setProgress(null);
    try {
      const noteId = await importAudio(picked);
      await qc.invalidateQueries();
      toast.success(t("importAudio.imported"));
      void navigate(`/notes/${noteId}`);
    } catch (e) {
      toast.error(errorMessage(e));
    } finally {
      setBusy(false);
      setProgress(null);
    }
  };

  if (!busy) {
    return (
      <Button
        variant="secondary"
        icon={<FileAudio className="h-4 w-4" />}
        onClick={() => void start()}
      >
        {t("importAudio.button")}
      </Button>
    );
  }
  const pct = progress && progress.total > 0 ? (100 * progress.done) / progress.total : undefined;
  return (
    <div className="flex items-center gap-3" role="status">
      <span className="text-sm text-text-secondary">
        {progress
          ? t("importAudio.transcribing", { done: progress.done, total: progress.total })
          : t("importAudio.reading")}
      </span>
      <ProgressBar label={t("importAudio.progress")} value={pct} className="w-32" />
      <Button variant="ghost" size="sm" onClick={() => void cancelImport()}>
        {t("common.cancel")}
      </Button>
    </div>
  );
}
