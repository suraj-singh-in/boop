import { useEffect, useState } from "react";
import { useT } from "@/i18n";
import { getSessionAudio } from "@/lib/ipc/commands";

/** Plays a session's kept recording (T-105). Renders nothing when none was kept. */
export function Recording({ sessionId }: { sessionId: string }) {
  const t = useT();
  const [url, setUrl] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    let made: string | null = null;
    getSessionAudio(sessionId)
      .then((bytes) => {
        if (!alive || bytes.byteLength === 0) return;
        made = URL.createObjectURL(new Blob([bytes], { type: "audio/wav" }));
        setUrl(made);
      })
      // No recording or no access: the player just doesn't appear.
      .catch(() => undefined);
    return () => {
      alive = false;
      if (made) URL.revokeObjectURL(made);
    };
  }, [sessionId]);

  if (!url) return null;
  return (
    <section aria-labelledby="recording-title" className="mt-6">
      <h2 id="recording-title" className="mb-2 text-sm font-medium text-text">
        {t("recording.title")}
      </h2>
      <audio controls src={url} className="w-full" aria-labelledby="recording-title" />
    </section>
  );
}
